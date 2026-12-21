//! Dictionary hyphenation for English (DoD T8): Liang's algorithm over TeX's own pattern files,
//! which are kept whole, licences included, in `patterns/`.

use std::collections::HashMap;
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

#[derive(Debug, Default)]
struct Patterns {
    /// Letters of a pattern to the values between them.
    values: HashMap<Box<[u8]>, Box<[u8]>>,
    exceptions: HashMap<Box<[u8]>, Box<[usize]>>,
    longest: usize,
}

impl Patterns {
    /// Reads the `\patterns{…}` and `\hyphenation{…}` groups of a TeX hyphenation file.
    fn parse(tex: &str) -> Self {
        let mut out = Self::default();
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
            for entry in line.trim_end_matches('}').split_whitespace() {
                match group {
                    "\\patterns{" => out.add_pattern(entry),
                    "\\hyphenation{" => out.add_exception(entry),
                    _ => {}
                }
            }
            if ends {
                group = "";
            }
        }
        out
    }

    fn add_pattern(&mut self, entry: &str) {
        let mut letters = Vec::new();
        let mut values = vec![0];
        for b in entry.bytes() {
            if b.is_ascii_digit() {
                if let Some(v) = values.last_mut() {
                    *v = b - b'0';
                }
            } else {
                letters.push(b);
                values.push(0);
            }
        }
        self.longest = self.longest.max(letters.len());
        self.values.insert(letters.into(), values.into());
    }

    fn add_exception(&mut self, entry: &str) {
        let mut at = Vec::new();
        let mut letters = Vec::new();
        for b in entry.bytes() {
            if b == b'-' {
                at.push(letters.len());
            } else {
                letters.push(b);
            }
        }
        self.exceptions.insert(letters.into(), at.into());
    }

    fn points(&self, word: &str) -> Vec<usize> {
        let in_range = |at: &usize| *at >= LEFT && at + RIGHT <= word.len();
        if let Some(at) = self.exceptions.get(word.as_bytes()) {
            return at.iter().copied().filter(in_range).collect();
        }
        let mut dotted = Vec::with_capacity(word.len() + 2);
        dotted.push(b'.');
        dotted.extend_from_slice(word.as_bytes());
        dotted.push(b'.');
        let mut levels = vec![0; dotted.len() + 1];
        for from in 0..dotted.len() {
            for to in from + 1..=dotted.len().min(from + self.longest) {
                let Some(values) = self.values.get(&dotted[from..to]) else {
                    continue;
                };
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
                .lines()
                .map(|w| (hyphenated(lang, &w.replace('-', "")), w))
                .filter(|(ours, reference)| ours != reference)
                .collect();
            let total = list.lines().count();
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
