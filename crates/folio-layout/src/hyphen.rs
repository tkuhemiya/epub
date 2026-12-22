//! Dictionary hyphenation for English (DoD T8): Liang's algorithm over TeX's own patterns, kept
//! in `patterns/` with their licences, many to a line.

use std::sync::OnceLock;

/// Which English a book is in, from its language tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum English {
    American,
    British,
}

/// Letters kept before the first hyphen and after the last, as the pattern files ask.
const LEFT: usize = 2;
const RIGHT: usize = 3;

impl English {
    /// Tags without a region are taken as American, as TeX does. None for another language: its
    /// words aren't hyphenated at all.
    #[must_use]
    pub fn from_tag(tag: Option<&str>) -> Option<Self> {
        let tag = tag.unwrap_or("en").trim().to_ascii_lowercase();
        let mut parts = tag.split(['-', '_']);
        if !matches!(parts.next(), Some("en" | "eng" | "")) {
            return None;
        }
        let american = parts
            .next()
            .is_none_or(|region| matches!(region, "us" | "ca" | "ph" | "pr"));
        Some(if american {
            Self::American
        } else {
            Self::British
        })
    }

    fn patterns(self) -> &'static Patterns {
        static AMERICAN: OnceLock<Patterns> = OnceLock::new();
        static BRITISH: OnceLock<Patterns> = OnceLock::new();
        match self {
            Self::American => {
                AMERICAN.get_or_init(|| Patterns::parse(include_str!("../patterns/en-us.tex")))
            }
            Self::British => {
                BRITISH.get_or_init(|| Patterns::parse(include_str!("../patterns/en-gb.tex")))
            }
        }
    }

    /// Byte offsets in `word` where it may break with a hyphen. Quotes and punctuation around the
    /// word are fine; a word already hyphenated, with digits, or in capitals isn't broken.
    #[must_use]
    pub fn breaks(self, word: &str) -> Vec<usize> {
        let Some(start) = word.find(char::is_alphabetic) else {
            return Vec::new();
        };
        let letters = word[start..]
            .find(|c: char| !c.is_alphabetic())
            .map_or(&word[start..], |end| &word[start..start + end]);
        let rest = &word[start + letters.len()..];
        // "Elizabeth's" is Elizabeth; "didn't" and "well-known" are left whole.
        let ending = rest.trim_start_matches(['’', '\'']);
        let whole = rest.chars().all(|c| !c.is_alphanumeric())
            || (ending.len() < rest.len()
                && ending.starts_with('s')
                && !ending[1..].contains(char::is_alphanumeric));
        let capitals = letters.chars().skip(1).any(char::is_uppercase);
        if !whole || capitals || !letters.is_ascii() || letters.len() < LEFT + RIGHT {
            return Vec::new();
        }
        self.patterns()
            .points(&letters.to_ascii_lowercase())
            .into_iter()
            .map(|at| start + at)
            .collect()
    }
}

/// A pattern's letters, without the digits between them.
fn letters(entry: &str) -> impl Iterator<Item = u8> {
    entry.bytes().filter(|b| !b.is_ascii_digit())
}

/// The patterns in the order of their letters, end to end in a few long arrays: a table of
/// thousands of small boxes takes ten times the memory.
#[derive(Debug, Default)]
struct Patterns {
    letters: Vec<u8>,
    /// The values around each letter, one more than there are letters.
    values: Vec<u8>,
    /// Where each pattern's letters begin; the values begin its index further on.
    starts: Vec<u32>,
    /// Whole words TeX breaks its own way, hyphens and all.
    exceptions: Vec<&'static str>,
}

impl Patterns {
    /// Reads the `\patterns{…}` and `\hyphenation{…}` groups of a TeX hyphenation file.
    fn parse(tex: &'static str) -> Self {
        let mut out = Self::default();
        let mut patterns = Vec::new();
        let mut group = "";
        for line in tex.lines() {
            let mut line = line.split('%').next().unwrap_or_default().trim();
            for name in ["\\patterns{", "\\hyphenation{"] {
                if let Some(rest) = line.strip_prefix(name) {
                    group = name;
                    line = rest.trim();
                }
            }
            let ends = line.ends_with('}');
            let entries = line.trim_end_matches('}').split_whitespace();
            match group {
                "\\patterns{" => patterns.extend(entries),
                "\\hyphenation{" => out.exceptions.extend(entries),
                _ => {}
            }
            if ends {
                group = "";
            }
        }
        patterns.sort_unstable_by(|a, b| letters(a).cmp(letters(b)));
        out.starts.reserve_exact(patterns.len());
        for entry in patterns {
            out.add_pattern(entry);
        }
        out.letters.shrink_to_fit();
        out.values.shrink_to_fit();
        out.exceptions.shrink_to_fit();
        out
    }

    fn add_pattern(&mut self, entry: &str) {
        self.starts
            .push(u32::try_from(self.letters.len()).unwrap_or(u32::MAX));
        self.values.push(0);
        for b in entry.bytes() {
            if b.is_ascii_digit() {
                if let Some(v) = self.values.last_mut() {
                    *v = b - b'0';
                }
            } else {
                self.letters.push(b);
                self.values.push(0);
            }
        }
    }

    /// Where pattern `i`'s letters are.
    fn span(&self, i: usize) -> std::ops::Range<usize> {
        let start = |i: usize| {
            self.starts
                .get(i)
                .map_or(self.letters.len(), |s| *s as usize)
        };
        start(i)..start(i + 1)
    }

    fn points(&self, word: &str) -> Vec<usize> {
        let in_range = |at: &usize| *at >= LEFT && at + RIGHT <= word.len();
        let own = |e: &&&str| e.bytes().filter(|b| *b != b'-').eq(word.bytes());
        if let Some(broken) = self.exceptions.iter().find(own) {
            let hyphens = broken.match_indices('-').enumerate();
            return hyphens
                .map(|(before, (at, _))| at - before)
                .filter(in_range)
                .collect();
        }
        let mut dotted = Vec::with_capacity(word.len() + 2);
        dotted.push(b'.');
        dotted.extend_from_slice(word.as_bytes());
        dotted.push(b'.');
        let mut levels = vec![0; dotted.len() + 1];
        for from in 0..dotted.len() {
            // The patterns that begin with the letters read so far; the shortest comes first.
            let mut like = 0..self.starts.len();
            for (depth, letter) in dotted[from..].iter().enumerate() {
                let next = |i: usize| self.letters[self.span(i)].get(depth).copied();
                let begin = first(like.clone(), |i| next(i) < Some(*letter));
                like = begin..first(begin..like.end, |i| next(i) == Some(*letter));
                if like.is_empty() {
                    break;
                }
                let span = self.span(like.start);
                if span.len() != depth + 1 {
                    continue;
                }
                let values = &self.values[span.start + like.start..=span.end + like.start];
                for (level, v) in levels[from..].iter_mut().zip(values) {
                    *level = (*level).max(*v);
                }
            }
        }
        // `levels[i]` is the value before byte i of the dotted word; the dot shifts it by one.
        (1..word.len())
            .filter(in_range)
            .filter(|at| levels[at + 1] % 2 == 1)
            .collect()
    }
}

/// The first of a run of indices that `before` no longer holds for.
fn first(within: std::ops::Range<usize>, before: impl Fn(usize) -> bool) -> usize {
    let (mut lo, mut hi) = (within.start, within.end);
    while lo < hi {
        let mid = lo.midpoint(hi);
        if before(mid) {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo
}

#[cfg(test)]
mod tests {
    use super::English;

    fn hyphenated(lang: English, word: &str) -> String {
        let mut out = word.to_owned();
        for at in lang.breaks(word).into_iter().rev() {
            out.insert(at, '-');
        }
        out
    }

    // DoD T8: at least 99% agreement with a reference list. The lists hold 1,500 words of real
    // books, hyphenated by a separate implementation (Pyphen) over the same patterns, plus TeX's
    // exceptions.
    #[test]
    fn hyphenation_matches_the_reference_lists() {
        for (lang, list) in [
            (English::American, include_str!("../patterns/en-us.words")),
            (English::British, include_str!("../patterns/en-gb.words")),
        ] {
            let wrong: Vec<(String, &str)> = list
                .split_whitespace()
                .map(|w| (hyphenated(lang, &w.replace('-', "")), w))
                .filter(|(ours, reference)| ours != reference)
                .collect();
            let total = list.split_whitespace().count();
            assert!(total >= 1500);
            assert!(wrong.len() * 100 <= total, "{lang:?}: {wrong:?}");
        }
    }

    // DoD T8: the book's language tag picks the patterns.
    #[test]
    fn the_language_tag_picks_the_patterns() {
        assert_eq!(English::from_tag(Some("en-GB")), Some(English::British));
        assert_eq!(English::from_tag(Some("en-us")), Some(English::American));
        assert_eq!(English::from_tag(None), Some(English::American));
        assert_eq!(English::from_tag(Some("fr")), None);
    }

    #[test]
    fn only_plain_words_break() {
        let us = |w| hyphenated(English::American, w);
        assert_eq!(us("“Necessary,”"), "“Nec-es-sary,”");
        assert_eq!(us("reader’s"), "reader’s");
        for whole in ["didn’t", "well-known", "NATO", "the", "a1b2c3d4", "—"] {
            assert_eq!(us(whole), whole);
        }
    }
}
