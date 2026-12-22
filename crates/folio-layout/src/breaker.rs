//! Line breaking for text Rune can't break for us: justified paragraphs (DoD T7), chosen
//! total-fit as TeX does (Knuth and Plass) with dictionary hyphens (T8), and text with extra word
//! spacing (T6), filled line by line.
//!
//! Positions are byte offsets, so a different number of lines moves pages harmlessly.

use std::ops::Range;

use folio_doc::TextAlign;

use crate::hyphen::English;
use crate::paragraph::{Line, Measure, Paragraph, tracked};

/// How far a space may grow at full stretch and shrink at most, as shares of itself.
const STRETCH: f32 = 0.5;
const SHRINK: f32 = 1.0 / 3.0;
/// A space on a justified line grows to this many times itself at most; a line that would need
/// more is left ragged.
const WIDEST: f32 = 2.5;
/// Letters move apart only once the spaces have grown by this share of themselves, and by at most
/// this share of the type size: far too little to see, but there are many letters to a space.
const EASE: f32 = 0.25;
const TRACKING: f32 = 0.025;
/// Words aren't hyphenated unless some line would stretch its spaces past this.
const TIGHT_ENOUGH: f32 = 1.0;
const HYPHEN: f32 = 50.0;
const HYPHENS_IN_A_ROW: f32 = 10_000.0;
const HYPHEN_BEFORE_LAST: f32 = 5_000.0;

/// A place a line may end and the next begin. The first stop is the start of the text.
#[derive(Debug, Clone, Copy)]
struct Stop {
    /// Where the next line begins, in bytes.
    next: usize,
    /// Where the line's text ends and the next line's begins, along the text set on one endless
    /// line.
    x_end: f32,
    x_next: f32,
    /// Spaces passed by then.
    spaces_end: u16,
    spaces_next: u16,
    hyphen: bool,
}

struct Text<'a> {
    p: &'a Paragraph,
    width: f32,
    space: f32,
    hyphen: f32,
}

/// The paragraph's lines at `width`, with its word spacing and alignment.
pub fn break_lines(
    p: &Paragraph,
    width: f32,
    language: Option<English>,
    m: &mut dyn Measure,
) -> Vec<Line> {
    let ragged = m.lines(p, width);
    let justify = p.align == TextAlign::Justify;
    if !justify && p.word_spacing == 0.0 {
        return ragged;
    }
    let Some(first) = p.text.find(' ') else {
        return ragged;
    };
    let mut text = Text {
        p,
        width,
        space: m.width(p, first..first + 1) + p.word_spacing,
        hyphen: 0.0,
    };
    if text.space <= 0.0 {
        return ragged;
    }
    if justify && language.is_some() {
        text.hyphen = m.hyphen(p);
    }
    let mut broken = Vec::with_capacity(ragged.len());
    let mut start = 0;
    for part in p.text.split('\n') {
        let range = start..start + part.len();
        start = range.end + 1;
        let Some(lines) = text.lines(range, justify, language, m) else {
            return ragged;
        };
        broken.extend(lines);
    }
    let rows = rows(&ragged, broken.len());
    broken
        .into_iter()
        .zip(rows)
        .map(|(line, (top, bottom))| Line {
            top,
            bottom,
            ..line
        })
        .collect()
}

impl Text<'_> {
    /// One hard line's text, broken. None when a word doesn't fit on a line of its own.
    fn lines(
        &self,
        range: Range<usize>,
        justify: bool,
        language: Option<English>,
        m: &mut dyn Measure,
    ) -> Option<Vec<Line>> {
        let plain = self.stops(range.clone(), None, m);
        if !justify {
            return self
                .first_fit(&plain)
                .map(|ends| self.set(&plain, &ends, false));
        }
        if let Some(ends) = self.total_fit(&plain, TIGHT_ENOUGH) {
            return Some(self.set(&plain, &ends, true));
        }
        let stops = match language {
            Some(_) => self.stops(range, language, m),
            None => plain,
        };
        let ends = self.total_fit(&stops, f32::INFINITY)?;
        Some(self.set(&stops, &ends, true))
    }

    /// Everywhere the text may break: at spaces, after dashes and, given a language, at hyphens.
    fn stops(
        &self,
        range: Range<usize>,
        language: Option<English>,
        m: &mut dyn Measure,
    ) -> Vec<Stop> {
        let text = self.p.text.get(range.clone()).unwrap_or_default();
        let mut stops = vec![Stop {
            next: range.start,
            x_end: 0.0,
            x_next: 0.0,
            spaces_end: 0,
            spaces_next: 0,
            hyphen: false,
        }];
        let (mut x, mut spaces, mut end) = (0.0, 0_u16, range.start);
        for (i, word) in words(text).into_iter().enumerate() {
            let word = range.start + word.start..range.start + word.end;
            let (x_end, spaces_end) = (x, spaces);
            if word.start > end {
                x += self.space;
                spaces = spaces.saturating_add(1);
            }
            if i > 0 {
                stops.push(Stop {
                    next: word.start,
                    x_end,
                    x_next: x,
                    spaces_end,
                    spaces_next: spaces,
                    hyphen: false,
                });
            }
            let source = self.p.text.get(word.clone()).unwrap_or_default();
            for at in language.map(|l| l.breaks(source)).unwrap_or_default() {
                let at = word.start + at;
                let x = x + m.width(self.p, word.start..at);
                stops.push(Stop {
                    next: at,
                    x_end: x,
                    x_next: x,
                    spaces_end: spaces,
                    spaces_next: spaces,
                    hyphen: true,
                });
            }
            x += m.width(self.p, word.clone());
            end = word.end;
        }
        stops.push(Stop {
            next: range.end,
            x_end: x,
            x_next: x,
            spaces_end: spaces,
            spaces_next: spaces,
            hyphen: false,
        });
        stops
    }

    /// The natural width of the line between two stops, and the spaces in it.
    fn line(&self, from: &Stop, to: &Stop) -> (f32, f32) {
        let hyphen = if to.hyphen { self.hyphen } else { 0.0 };
        let spaces = to.spaces_end.saturating_sub(from.spaces_next);
        (to.x_end - from.x_next + hyphen, f32::from(spaces))
    }

    /// Fills each line in turn.
    fn first_fit(&self, stops: &[Stop]) -> Option<Vec<usize>> {
        let mut out = Vec::new();
        let mut from = 0;
        while from + 1 < stops.len() {
            let fits = stops[from + 1..]
                .iter()
                .take_while(|to| self.line(&stops[from], to).0 <= self.width)
                .count();
            if fits == 0 {
                return None;
            }
            from += fits;
            out.push(from);
        }
        Some(out)
    }

    /// The breaks whose lines are the least uneven together. `loosest` bounds how far any line
    /// may stretch, as a multiple of full stretch; None when no breaks stay within it.
    fn total_fit(&self, stops: &[Stop], loosest: f32) -> Option<Vec<usize>> {
        let last = stops.len() - 1;
        let mut best: Vec<(f32, usize)> = vec![(f32::INFINITY, 0); stops.len()];
        best[0].0 = 0.0;
        for to in 1..=last {
            for from in (0..to).rev() {
                let (natural, spaces) = self.line(&stops[from], &stops[to]);
                let spare = self.width - natural;
                let tight = natural - spaces * self.space * SHRINK;
                let hyphen = if stops[to].hyphen { self.hyphen } else { 0.0 };
                if tight - hyphen > self.width + 0.01 {
                    break;
                }
                if tight > self.width + 0.01 || !best[from].0.is_finite() {
                    continue;
                }
                let give = if spare >= 0.0 { STRETCH } else { SHRINK };
                let ratio = if to == last && spare >= 0.0 {
                    0.0
                } else {
                    spare / (spaces.max(1.0) * self.space * give)
                };
                if ratio > loosest {
                    continue;
                }
                let badness = badness(ratio);
                let mut cost = 10.0 + badness;
                if stops[to].hyphen {
                    cost += HYPHEN;
                }
                cost *= cost;
                if stops[to].hyphen && stops[from].hyphen {
                    cost += HYPHENS_IN_A_ROW;
                }
                if to == last && stops[from].hyphen {
                    cost += HYPHEN_BEFORE_LAST;
                }
                let total = best[from].0 + cost;
                if total < best[to].0 {
                    best[to] = (total, from);
                }
            }
        }
        if !best[last].0.is_finite() {
            return None;
        }
        let mut out = vec![last];
        let mut at = best[last].1;
        while at > 0 {
            out.push(at);
            at = best[at].1;
        }
        out.reverse();
        Some(out)
    }

    /// The chosen lines, with the points each of their spaces gains. Rows are filled in later.
    fn set(&self, stops: &[Stop], ends: &[usize], justify: bool) -> Vec<Line> {
        let mut from = 0;
        let mut out = Vec::with_capacity(ends.len());
        for &to in ends {
            let (natural, spaces) = self.line(&stops[from], &stops[to]);
            let spare = self.width - natural;
            let is_last = to + 1 == stops.len();
            let range = stops[from].next..stops[to].next;
            let (mut spacing, mut tracking) = (self.p.word_spacing, 0.0);
            if justify && spaces > 0.0 && (spare < 0.0 || !is_last) {
                let (each, apart) = self.share(&range, spare, spaces);
                if each <= self.space * (WIDEST - 1.0) {
                    spacing += each;
                    tracking = apart;
                }
            }
            out.push(Line {
                range,
                top: 0.0,
                bottom: 0.0,
                spacing,
                tracking,
                hyphen: stops[to].hyphen,
            });
            from = to;
        }
        out
    }

    /// The points each space and each letter of a line gains to fill `spare`.
    fn share(&self, range: &Range<usize>, spare: f32, spaces: f32) -> (f32, f32) {
        let beyond = spare - spaces * self.space * EASE;
        // Small capitals carry tracking of their own.
        if beyond <= 0.0 || self.p.style.small_caps {
            return (spare / spaces, 0.0);
        }
        let text = self.p.text.get(range.clone()).unwrap_or_default();
        let letters: usize = tracked(text.trim_end_matches(' '))
            .filter_map(|w| text.get(w))
            .map(|w| w.chars().count())
            .sum();
        if letters == 0 {
            return (spare / spaces, 0.0);
        }
        let letters = f32::from(u16::try_from(letters).unwrap_or(u16::MAX));
        let apart = (beyond / letters).min(self.p.size * TRACKING);
        ((spare - apart * letters) / spaces, apart)
    }
}

/// How bad a line is whose spaces stretch or shrink by `ratio` of what they may, as TeX has it up
/// to its ceiling. TeX counts every line past that the same, so one may end after two words if
/// the next is good; here it still gets worse, but slowly, so that no line spoils its neighbours
/// to save itself.
fn badness(ratio: f32) -> f32 {
    const CEILING: f32 = 4.64;
    let ratio = ratio.abs();
    100.0 * ratio.min(CEILING).powi(3) + 1000.0 * (ratio - CEILING).max(0.0)
}

/// Top and bottom of `n` lines: the measured ones when the count is unchanged, else the same
/// pitch from the first line's top. Lines of mixed heights take the tallest pitch, so nothing
/// drawn runs past the space kept for it.
fn rows(measured: &[Line], n: usize) -> Vec<(f32, f32)> {
    if n == measured.len() {
        return measured.iter().map(|l| (l.top, l.bottom)).collect();
    }
    let Some(first) = measured.first() else {
        return vec![(0.0, 0.0); n];
    };
    let height = |l: &Line| l.bottom - l.top;
    let tallest = measured.iter().map(height).fold(0.0, f32::max);
    // Measured tops are snapped to device pixels (25, 25, 24, 25 ...), so use the mean pitch when
    // the lines are within a point of each other.
    let even = measured
        .iter()
        .all(|l| (height(l) - height(first)).abs() <= 1.0);
    let gaps = f32::from(u16::try_from(measured.len() - 1).unwrap_or(u16::MAX));
    let pitch = match measured.last() {
        Some(last) if even && gaps > 0.0 => (last.top - first.top) / gaps,
        _ => tallest,
    };
    (0..n)
        .map(|i| {
            let top = first.top + pitch * f32::from(u16::try_from(i).unwrap_or(u16::MAX));
            (top, top + tallest)
        })
        .collect()
}

/// Byte ranges of the words: text between ASCII spaces, also split after a dash or hyphen inside
/// a word ("navigators—there", "well-known"), where a line may break too. Other spaces (an
/// indent's em spaces, a no-break space) belong to their word.
fn words(text: &str) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut start = None;
    let mut previous = ' ';
    for (i, c) in text.char_indices() {
        match (c == ' ', start) {
            (true, Some(s)) => {
                out.push(s..i);
                start = None;
            }
            (false, None) => start = Some(i),
            _ => {}
        }
        let next = i + c.len_utf8();
        let follows = text[next..].chars().next().unwrap_or(' ');
        let dash = match c {
            '\u{2014}' => follows.is_alphanumeric() || matches!(follows, '“' | '‘'),
            '-' | '\u{2013}' => previous.is_alphabetic() && follows.is_alphabetic(),
            _ => false,
        };
        if dash && let Some(s) = start {
            out.push(s..next);
            start = None;
        }
        previous = c;
    }
    if let Some(s) = start {
        out.push(s..text.len());
    }
    out
}

#[cfg(test)]
mod tests {
    // DoD T7: a closed-up em dash ("navigators—there") or a hyphen is a break, so a justified
    // line needn't carry both words as one; a dash before a space or at the end isn't split again.
    #[test]
    fn words_split_at_spaces_and_after_dashes() {
        let text = "a navigators\u{2014}there well-known b\u{2014} -5 c\u{2014}";
        let words: Vec<&str> = super::words(text).into_iter().map(|r| &text[r]).collect();
        assert_eq!(
            words,
            [
                "a",
                "navigators\u{2014}",
                "there",
                "well-",
                "known",
                "b\u{2014}",
                "-5",
                "c\u{2014}"
            ]
        );
    }
}
