//! Justified paragraphs (DoD T7): every line break chosen together, total-fit, so spaces stay
//! even down the page instead of one loose line after a tight one.
//!
//! The solver may set a paragraph in a different number of lines than ragged text (it can tighten
//! spaces to save a line). Positions are byte offsets, so a page break moving is harmless. New
//! lines sit at the paragraph's line pitch; a paragraph whose lines differ in height (mixed
//! sizes) keeps its ragged lines when the count changes, as does one the solver refuses.
//! (Holding the ragged line count, `LineCount::Ragged`, was 30x slower on long paragraphs.)

use std::ops::Range;

use rune_justify::{Options, solve};

use crate::paragraph::{Line, Measure, Paragraph};

/// Justifies `ragged`, the paragraph's lines as measured at `width`.
pub fn justify(p: &Paragraph, ragged: Vec<Line>, width: f32, m: &mut dyn Measure) -> Vec<Line> {
    if ragged.len() < 2 || p.text.contains('\n') {
        return ragged;
    }
    let words = words(&p.text);
    let Some(first_gap) = words.windows(2).map(|w| w[0].end..w[0].end + 1).next() else {
        return ragged;
    };
    let space = f64::from(m.width(p, first_gap));
    if space <= 0.0 {
        return ragged;
    }
    let mut jp = rune_justify::Paragraph::new(space);
    for (i, w) in words.iter().enumerate() {
        if let Some(prev) = i.checked_sub(1).and_then(|j| words.get(j)) {
            // Spaces stretch; a break after an em dash has no space to stretch.
            let spaces = w.start - prev.end;
            jp.push_gap(space * count(spaces), usize::from(spaces > 0));
        }
        let chars = p.text.get(w.clone()).map_or(0, |s| s.chars().count());
        jp.push_word(f64::from(m.width(p, w.clone())), count(chars), 0);
    }
    // No letter spacing and no hanging punctuation: the reader draws spaces wider, nothing else.
    let options = Options {
        tracking: 0.0,
        hanging: 0.0,
        opening: 0.0,
        ..Options::default()
    };
    let Ok(solved) = solve(&jp, &[f64::from(width)], &options) else {
        return ragged;
    };
    let Some(rows) = rows(&ragged, solved.lines.len()) else {
        return ragged;
    };
    let start_of = |line: &rune_justify::Line, i: usize| {
        if i == 0 {
            0
        } else {
            words.get(line.start).map_or(p.text.len(), |w| w.start)
        }
    };
    let mut out = Vec::with_capacity(ragged.len());
    for (i, (line, (top, bottom))) in solved.lines.iter().zip(rows).enumerate() {
        let end = solved
            .lines
            .get(i + 1)
            .map_or(p.text.len(), |next| start_of(next, i + 1));
        let spacing = if line.last || !line.word_spacing.is_finite() {
            0.0
        } else {
            narrow(line.word_spacing)
        };
        out.push(Line {
            range: start_of(line, i)..end,
            top,
            bottom,
            spacing,
        });
    }
    out
}

/// Top and bottom of `n` lines: the measured ones when the count is unchanged, else the same
/// pitch from the first line's top. None when the measured lines differ in height.
fn rows(ragged: &[Line], n: usize) -> Option<Vec<(f32, f32)>> {
    if n == ragged.len() {
        return Some(ragged.iter().map(|l| (l.top, l.bottom)).collect());
    }
    let first = ragged.first()?;
    let last = ragged.last()?;
    let height = first.bottom - first.top;
    // Measured tops are snapped to device pixels (25, 25, 24, 25 ...), so use the mean pitch and
    // allow a point of rounding either way; a real change of line height is far more.
    let gaps = f32::from(u16::try_from(ragged.len() - 1).unwrap_or(u16::MAX));
    let pitch = if ragged.len() > 1 {
        (last.top - first.top) / gaps
    } else {
        height
    };
    let even = ragged.windows(2).all(|w| {
        ((w[1].top - w[0].top) - pitch).abs() <= 1.0
            && ((w[1].bottom - w[1].top) - height).abs() <= 1.0
    });
    even.then(|| {
        (0..n)
            .map(|i| {
                let top = first.top + pitch * f32::from(u16::try_from(i).unwrap_or(u16::MAX));
                (top, top + height)
            })
            .collect()
    })
}

/// Byte ranges of the words: text between ASCII spaces, also split after a closed-up em dash
/// ("navigators—there"), where a line may break too. Other spaces (an indent's em spaces, a
/// no-break space) belong to their word.
fn words(text: &str) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut start = None;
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
        if c == '\u{2014}'
            && let Some(s) = start
            && text[next..].chars().next().is_some_and(|n| n != ' ')
        {
            out.push(s..next);
            start = None;
        }
    }
    if let Some(s) = start {
        out.push(s..text.len());
    }
    out
}

fn count(n: usize) -> f64 {
    f64::from(u32::try_from(n).unwrap_or(u32::MAX))
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "a space's extra width in points, far inside f32's range"
)]
fn narrow(x: f64) -> f32 {
    x as f32
}

#[cfg(test)]
mod tests {
    // DoD T7: a closed-up em dash ("navigators—there") is a break, so a justified line needn't
    // carry both words as one; an em dash before a space or at the end isn't split again.
    #[test]
    fn words_split_at_spaces_and_after_closed_up_em_dashes() {
        let text = "a navigators\u{2014}there b\u{2014} c\u{2014}";
        let words: Vec<&str> = super::words(text).into_iter().map(|r| &text[r]).collect();
        assert_eq!(
            words,
            ["a", "navigators\u{2014}", "there", "b\u{2014}", "c\u{2014}"]
        );
    }
}
