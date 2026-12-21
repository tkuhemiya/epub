//! Search inside a book, with each result in its sentence (DoD N8).

use folio_doc::Position;

use crate::Book;
use crate::book::Spot;

/// More results than this won't be read; the search says so and stops.
pub const MOST: usize = 300;
/// Characters shown either side of a match.
const CONTEXT: usize = 48;

/// One match: where it is, and the text around it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub at: Spot,
    /// The match's end in the same block.
    pub end: usize,
    pub before: String,
    pub text: String,
    pub after: String,
}

/// Letters compare without case, and typed quotes and hyphens match typeset ones.
fn fold(c: char) -> char {
    match c {
        '’' | '‘' => '\'',
        '“' | '”' => '"',
        '\u{a0}' | '\n' | '\t' => ' ',
        '\u{2010}' | '\u{2011}' => '-',
        c if c.is_ascii() => c.to_ascii_lowercase(),
        c => c.to_lowercase().next().unwrap_or(c),
    }
}

/// Byte ranges of `needle` (already folded) in `text`.
fn matches(text: &str, needle: &[char]) -> Vec<(usize, usize)> {
    let Some(&first) = needle.first() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut from = 0;
    for (at, c) in text.char_indices() {
        if at < from || fold(c) != first {
            continue;
        }
        let mut rest = text[at..].char_indices();
        let end = needle.iter().try_fold(at, |_, want| {
            let (i, c) = rest.next()?;
            (fold(c) == *want).then_some(at + i + c.len_utf8())
        });
        if let Some(end) = end {
            out.push((at, end));
            from = end;
        }
    }
    out
}

/// The text just before `at`, cut at a word.
fn before(text: &str, at: usize) -> String {
    let head = &text[..at];
    let start = head
        .char_indices()
        .rev()
        .take(CONTEXT)
        .last()
        .map_or(at, |(i, _)| i);
    let cut = if start == 0 {
        head
    } else {
        head[start..].split_once(' ').map_or("", |(_, t)| t)
    };
    let dots = if cut.len() < head.len() { "…" } else { "" };
    format!("{dots}{}", cut.replace(['\n', '\t'], " "))
}

fn after(text: &str, at: usize) -> String {
    let tail = &text[at..];
    let end = tail
        .char_indices()
        .nth(CONTEXT)
        .map_or(tail.len(), |(i, _)| i);
    let cut = if end == tail.len() {
        tail
    } else {
        tail[..end].rsplit_once(' ').map_or("", |(t, _)| t)
    };
    let dots = if cut.len() < tail.len() { "…" } else { "" };
    format!("{}{dots}", cut.replace(['\n', '\t'], " "))
}

impl Book {
    /// Every match in reading order, up to [`MOST`]. Parses chapters not read yet, and keeps
    /// them, so the next search is faster.
    pub fn find(&self, query: &str) -> Vec<Hit> {
        let needle: Vec<char> = query.trim().chars().map(fold).collect();
        let mut out = Vec::new();
        if needle.is_empty() {
            return out;
        }
        for chapter in 0..self.chapter_count() {
            let Some(content) = self.chapter(chapter) else {
                continue;
            };
            for (block, text) in content.blocks.iter().enumerate() {
                let Some(text) = text.text() else { continue };
                for (byte, end) in matches(text, &needle) {
                    out.push(Hit {
                        at: Spot {
                            chapter,
                            pos: Position { block, byte },
                        },
                        end,
                        before: before(text, byte),
                        text: text[byte..end].to_owned(),
                        after: after(text, end),
                    });
                    if out.len() >= MOST {
                        return out;
                    }
                }
            }
        }
        out
    }
}
