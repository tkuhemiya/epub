//! Finding the text under a finger, selecting it, and highlights and notes on it (DoD H1, H2).

use std::ops::Range;

use folio_core::{Highlight, Marker};
use folio_doc::{BlockContent, Chapter, Position, TextAlign, book_cfi};
use folio_layout::{Item, Layout, Line, Measure, Settings, TextRun};
use rune::TextEdit;

use crate::Book;
use crate::book::Spot;
use crate::state::State;

/// Text being selected or selected, from `start` to just before `end`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Selection {
    pub chapter: usize,
    pub start: Position,
    pub end: Position,
    /// The word the finger went down on, which stays selected whichever way it drags.
    first: (Position, Position),
    /// Where the finger is, so the buttons can keep out of its way.
    pub low: bool,
    /// The finger is still down.
    pub dragging: bool,
}

/// The highlight being looked at, and its note being written.
#[derive(Debug, Default)]
pub struct NoteEdit {
    /// Index into the book's highlights.
    pub highlight: usize,
    pub edit: TextEdit,
}

/// Width of the line's text up to byte `to` of the paragraph, spacing included.
fn reach(run: &TextRun, line: &Line, to: usize, m: &mut dyn Measure) -> f32 {
    m.width(&run.paragraph, line.range.start..to) + run.paragraph.added(line, to)
}

/// Where in the line `x` falls: the byte of the character under it. None outside the text.
fn byte_at(run: &TextRun, item: &Item, line: &Line, x: f32, m: &mut dyn Measure) -> Option<usize> {
    const SLACK: f32 = 6.0;
    let text = run.paragraph.text.get(line.range.clone())?;
    let end = line.range.start + text.trim_end().len();
    let width = reach(run, line, end, m);
    let left = match run.paragraph.align {
        TextAlign::Start | TextAlign::Justify => 0.0,
        TextAlign::Center => (item.width - width) / 2.0,
        TextAlign::End => item.width - width,
    };
    let x = x - item.x - left;
    if x < -SLACK || x > width + SLACK {
        return None;
    }
    let stops: Vec<usize> = text
        .char_indices()
        .map(|(i, _)| line.range.start + i)
        .take_while(|&i| i < end)
        .collect();
    let after = stops.partition_point(|&at| reach(run, line, at, m) <= x.max(0.0));
    stops.get(after.saturating_sub(1)).copied()
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '\'' | '’' | '-' | '\u{ad}')
}

/// The word around byte `at`, or the one character there when it isn't in a word.
fn word_at(text: &str, at: usize) -> Range<usize> {
    let Some(here) = text.get(at..).and_then(|t| t.chars().next()) else {
        return at..at;
    };
    if !is_word(here) {
        return at..at + here.len_utf8();
    }
    let start = text[..at]
        .char_indices()
        .rev()
        .take_while(|(_, c)| is_word(*c))
        .last()
        .map_or(at, |(i, _)| i);
    let end = text[at..]
        .find(|c| !is_word(c))
        .map_or(text.len(), |i| at + i);
    // A quotation mark that closes on the word isn't part of it.
    let trimmed = text[start..end].trim_end_matches(['’', '\'', '-']);
    start..(start + trimmed.len()).max(at + here.len_utf8())
}

/// The page's items that show some of `start..end` in the block text.
pub fn covers(run: &TextRun, start: Position, end: Position) -> Option<Range<usize>> {
    if run.block < start.block || run.block > end.block {
        return None;
    }
    let from = if run.block == start.block {
        start.byte
    } else {
        0
    };
    let to = if run.block == end.block {
        end.byte
    } else {
        usize::MAX / 2
    };
    let last = run.base + run.paragraph.text.len() - run.paragraph.prefix;
    let (from, to) = (from.max(run.base), to.min(last));
    (from < to).then(|| run.offset(from)..run.offset(to))
}

impl Book {
    fn page_items<'l>(&self, layout: &'l Layout) -> &'l [Item] {
        let page = layout.page_of(self.at.pos);
        layout.pages.get(page).map_or(&[], |p| p.items.as_slice())
    }

    /// The text position under a point of the column. None between paragraphs or past a line's
    /// end.
    pub fn text_at(&self, settings: &Settings, x: f32, y: f32) -> Option<Position> {
        let layout = self.layout(self.at.chapter, settings)?;
        let chapter = self.chapter(self.at.chapter)?;
        let mut m = self.measure(&chapter, settings);
        self.page_items(&layout).iter().find_map(|item| {
            if y < item.y || y > item.y + item.height {
                return None;
            }
            let (run, lines) = layout.lines(item)?;
            let top = lines.first()?.top;
            let line = lines
                .iter()
                .find(|l| y - item.y <= l.bottom - top)
                .or(lines.last())?;
            let byte = byte_at(run, item, line, x, &mut m)?;
            Some(run.position(byte))
        })
    }

    /// The link at a position, whether it is marked as a note reference, and its text.
    pub fn link_at(&self, at: Position) -> Option<(String, bool, String)> {
        let chapter = self.chapter(self.at.chapter)?;
        let BlockContent::Text { text, spans } = &chapter.blocks.get(at.block)?.content else {
            return None;
        };
        let i = spans.iter().position(|s| s.range.contains(&at.byte))?;
        let link = spans[i].link.clone()?;
        // One link can be several runs: a superscript inside it, say.
        let same = |s: &&folio_doc::Span| s.link.as_ref() == Some(&link);
        let first = spans[..i].iter().rev().take_while(same).last();
        let last = spans[i..].iter().take_while(same).last();
        let start = first.map_or(spans[i].range.start, |s| s.range.start);
        let end = last.map_or(spans[i].range.end, |s| s.range.end);
        let label = text.get(start..end).unwrap_or_default().to_owned();
        Some((link, spans[i].noteref, label))
    }

    /// The highlight a position of this chapter is in.
    pub(crate) fn highlight_at(&self, at: Position) -> Option<usize> {
        self.highlights_in(self.at.chapter)
            .into_iter()
            .find(|(_, start, end)| *start <= at && at < *end)
            .map(|(i, _, _)| i)
    }

    fn word(&self, at: Position) -> Option<(Position, Position)> {
        let chapter = self.chapter(self.at.chapter)?;
        let text = chapter.blocks.get(at.block)?.text()?;
        let word = word_at(text, at.byte);
        let place = |byte| Position {
            block: at.block,
            byte,
        };
        Some((place(word.start), place(word.end)))
    }
}

impl State {
    /// A long press: selects the word under it (H1).
    pub fn begin_selection(&mut self, x: f32, y: f32) {
        self.selection = None;
        if self.menu || self.panel.is_some() || self.popup.is_some() || self.note.is_some() {
            return;
        }
        let Some((book, settings)) = self
            .book
            .as_ref()
            .and_then(|b| Some((b, b.last_settings()?)))
        else {
            return;
        };
        let (cx, cy) = self.column_point(x, y, &settings);
        let word = book.text_at(&settings, cx, cy).and_then(|at| book.word(at));
        let chapter = book.at.chapter;
        self.selection = word.map(|(start, end)| Selection {
            chapter,
            start,
            end,
            first: (start, end),
            low: y > settings.geometry.height * 0.5,
            dragging: true,
        });
    }

    /// The finger moved: the selection runs from the first word to the one under it.
    pub fn extend_selection(&mut self, x: f32, y: f32) {
        let (Some(book), Some(selection)) = (&self.book, self.selection) else {
            return;
        };
        let Some(settings) = book.last_settings() else {
            return;
        };
        let (cx, cy) = self.column_point(x, y, &settings);
        let Some((start, end)) = book.text_at(&settings, cx, cy).and_then(|at| book.word(at))
        else {
            return;
        };
        self.selection = Some(Selection {
            start: selection.first.0.min(start),
            end: selection.first.1.max(end),
            low: y > settings.geometry.height * 0.5,
            ..selection
        });
    }

    pub fn end_selection(&mut self) {
        if let Some(selection) = &mut self.selection {
            selection.dragging = false;
        }
    }

    pub fn selected_text(&self) -> String {
        let (Some(book), Some(s)) = (&self.book, self.selection) else {
            return String::new();
        };
        book.text_between(s.chapter, s.start, s.end)
    }

    /// Highlights the selection (H1), replacing highlights it covers, and returns the new
    /// highlight's index. Their notes are carried over.
    pub fn highlight(&mut self, marker: Marker) -> Option<usize> {
        let selection = self.selection.take()?;
        let text = {
            let book = self.book.as_ref()?;
            book.text_between(selection.chapter, selection.start, selection.end)
        };
        let book = self.book.as_mut()?;
        let chapter = book.chapter(selection.chapter)?;
        let cfi = |pos| book_cfi(selection.chapter, &chapter, pos);
        let (start, end) = (cfi(selection.start)?, cfi(selection.end)?);
        let covered: Vec<usize> = book
            .highlights_in(selection.chapter)
            .into_iter()
            .filter(|(_, a, b)| *a >= selection.start && *b <= selection.end)
            .map(|(i, _, _)| i)
            .collect();
        let mut notes = Vec::new();
        for i in covered.into_iter().rev() {
            let old = book.about.highlights.remove(i);
            notes.extend((!old.note.is_empty()).then_some(old.note));
        }
        notes.reverse();
        let title = book.chapter_title(Spot {
            chapter: selection.chapter,
            pos: selection.start,
        });
        let new = Highlight {
            start,
            end,
            chapter: selection.chapter,
            chapter_title: title,
            text,
            note: notes.join("\n"),
            marker,
            at: crate::flow::now_ms() / 1000,
        };
        let index = place_in_order(&mut book.about.highlights, new, &chapter);
        self.save_highlights();
        Some(index)
    }

    /// Highlights the selection and opens its note to be written: two taps from the selection.
    pub fn annotate(&mut self) {
        if let Some(index) = self.highlight(Marker::default()) {
            self.edit_note(index);
        }
    }

    pub fn edit_note(&mut self, highlight: usize) {
        let note = self
            .book
            .as_ref()
            .and_then(|b| b.about.highlights.get(highlight))
            .map(|h| h.note.clone());
        self.note = note.map(|text| NoteEdit {
            highlight,
            edit: TextEdit::new(text),
        });
    }

    /// Opens the highlight under a tap. False when there is none.
    pub(crate) fn open_highlight_at(&mut self, at: Position) -> bool {
        let found = self.book.as_ref().and_then(|b| b.highlight_at(at));
        if let Some(index) = found {
            self.edit_note(index);
        }
        found.is_some()
    }

    /// Keeps the note as written so far.
    pub fn keep_note(&mut self) {
        let Some(note) = self.note.take() else { return };
        let Some(book) = &mut self.book else { return };
        if let Some(h) = book.about.highlights.get_mut(note.highlight)
            && h.note != note.edit.text.trim()
        {
            note.edit.text.trim().clone_into(&mut h.note);
            self.save_highlights();
        }
    }

    pub fn set_marker(&mut self, highlight: usize, marker: Marker) {
        let Some(book) = &mut self.book else { return };
        if let Some(h) = book.about.highlights.get_mut(highlight) {
            h.marker = marker;
            self.save_highlights();
        }
    }

    pub fn delete_highlight(&mut self, highlight: usize) {
        self.note = None;
        let Some(book) = &mut self.book else { return };
        if highlight < book.about.highlights.len() {
            book.about.highlights.remove(highlight);
            self.save_highlights();
        }
    }

    fn save_highlights(&self) {
        if let (Some(book), Some(shelf)) = (&self.book, &self.shelf) {
            shelf.save_highlights(&book.id, &book.about.highlights);
        }
    }

    /// Goes to a highlight's place.
    pub fn go_to_highlight(&mut self, highlight: usize) {
        let place = self.book.as_ref().and_then(|b| {
            let chapter = b.about.highlights.get(highlight)?.chapter;
            let found = b.highlights_in(chapter);
            let (_, pos, _) = found.iter().find(|(i, _, _)| *i == highlight)?;
            Some(Spot { chapter, pos: *pos })
        });
        if let Some(spot) = place {
            self.jump(spot);
        }
    }
}

/// Inserts a highlight in reading order and returns where it went.
fn place_in_order(all: &mut Vec<Highlight>, new: Highlight, chapter: &Chapter) -> usize {
    let pos = chapter.position_of_cfi(&new.start);
    let at = all.partition_point(|h| {
        h.chapter < new.chapter
            || h.chapter == new.chapter && chapter.position_of_cfi(&h.start) <= pos
    });
    all.insert(at, new);
    at
}

#[cfg(test)]
mod tests {
    use super::word_at;

    // DoD H1: a long press takes the word, without the punctuation around it.
    #[test]
    fn a_word_ends_at_its_punctuation() {
        let text = "said “don’t go,” well-known ‘cats’ — I";
        let word = |needle: &str| {
            let at = text.find(needle).unwrap();
            &text[word_at(text, at)]
        };
        assert_eq!(word("on’t"), "don’t");
        assert_eq!(word("go"), "go");
        assert_eq!(word("known"), "well-known");
        assert_eq!(word("ats"), "cats");
        assert_eq!(word("—"), "—");
    }
}
