//! A block's text prepared for measuring and drawing, with the reader's settings applied.

use std::ops::Range;

use folio_core::{Align, Formatting, ParagraphStyle};
use folio_doc::{Block, BlockContent, BlockRole, FontFamily, InlineStyle, Span, TextAlign};

use crate::Settings;

/// Characters prepended for a first-line indent. Rune lays out the measured text and the drawn
/// text identically, so a prefix of em and sixth-em spaces keeps both in step.
const EM_SPACE: char = '\u{2003}';
const SIXTH_SPACE: char = '\u{2006}';

/// One block's text, ready to lay out.
#[derive(Debug, Clone, PartialEq)]
pub struct Paragraph {
    /// The text with any indent prefix.
    pub text: String,
    /// Byte length of the indent prefix; block offsets are `text` offsets minus this.
    pub prefix: usize,
    /// Runs over `text`, sizes relative to `size`.
    pub spans: Vec<Span>,
    /// Font size in points.
    pub size: f32,
    /// Line height in points.
    pub line_height: f32,
    pub align: TextAlign,
    /// Base style of the block.
    pub style: InlineStyle,
    /// Extra left inset in points (blockquotes, lists).
    pub inset_left: f32,
    pub inset_right: f32,
    /// How far left of the rest the first line starts: a hanging indent.
    pub hang: f32,
    /// Points added after every letter (T6).
    pub letter_spacing: f32,
    /// Points added to every space, on top of the letter spacing (T6).
    pub word_spacing: f32,
}

/// A measured visual line, in paragraph coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    /// Byte range in [`Paragraph::text`], without the trailing newline.
    pub range: Range<usize>,
    pub top: f32,
    pub bottom: f32,
    /// Points added to each space: the reader's word spacing, and what justifying the line gives
    /// or takes away.
    pub spacing: f32,
    /// Points added after each letter of the words [`tracked`] names, so that a loose justified
    /// line needn't put all its slack into the spaces (T7).
    pub tracking: f32,
    /// The line ends inside a word and is drawn with a hyphen (T8).
    pub hyphen: bool,
}

/// Letter pairs some bundled face draws as one glyph. Spacing the letters apart undoes that, which
/// changes the word's look and its width.
const LIGATURES: [&str; 10] = ["ff", "fi", "fl", "fj", "ft", "fb", "fh", "fk", "Th", "tt"];

/// The words of `text` whose letters may be spaced a little apart.
pub fn tracked(text: &str) -> impl Iterator<Item = Range<usize>> + '_ {
    let mut at = 0;
    text.split(' ').filter_map(move |word| {
        let start = at;
        at += word.len() + 1;
        let plain = word.chars().any(char::is_alphabetic)
            && !LIGATURES.iter().any(|pair| word.contains(pair));
        plain.then_some(start..start + word.len())
    })
}

/// Breaks a paragraph into lines at a width. Implemented over Rune's text engine by the app,
/// and by a fixed-advance fake in tests.
pub trait Measure {
    fn lines(&mut self, paragraph: &Paragraph, width: f32) -> Vec<Line>;
    /// The advance of `range` of the paragraph's text, set on one line in its own styles.
    fn width(&mut self, paragraph: &Paragraph, range: Range<usize>) -> f32;
    /// The advance of a hyphen in the paragraph's base style.
    fn hyphen(&mut self, paragraph: &Paragraph) -> f32;
}

/// What to draw for some lines of a paragraph.
#[derive(Debug, Clone, PartialEq)]
pub struct Fragment {
    /// The lines' text, each ending in a hard break so it breaks where it was measured.
    pub text: String,
    /// Runs re-based onto `text`.
    pub spans: Vec<Span>,
    /// Runs whose characters are each followed by some extra points: spaces, which may lose some
    /// too, and the letters of loose lines.
    pub spacing: Vec<(Range<usize>, f32)>,
    /// Which bytes of the paragraph each stretch of `text` shows, and where it starts in `text`.
    map: Vec<(Range<usize>, usize)>,
}

impl Fragment {
    /// Where `range` of the paragraph is drawn in `text`, a piece for each line it touches.
    pub fn drawn(&self, range: &Range<usize>) -> Vec<Range<usize>> {
        self.map
            .iter()
            .filter_map(|(src, dst)| {
                let start = range.start.max(src.start);
                let end = range.end.min(src.end);
                (start < end).then(|| dst + (start - src.start)..dst + (end - src.start))
            })
            .collect()
    }
}

/// Vertical spacing of a block in points, after the reader's settings (T9, T14).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spacing {
    pub top: f32,
    pub bottom: f32,
}

/// Prepares block `index`. `prev` is the previous block, used to drop the indent of a
/// paragraph that follows a heading or a break, as books do.
pub fn prepare(
    block: &Block,
    prev: Option<&Block>,
    settings: &Settings,
) -> Option<(Paragraph, Spacing)> {
    let BlockContent::Text { text, spans } = &block.content else {
        return None;
    };
    let t = settings.typography;
    let st = &block.style;
    let publisher = settings.formatting == Formatting::Publisher;
    let body = st.role == BlockRole::Body && !publisher;
    // T14: body paragraphs take the reader's size, alignment, indent and spacing.
    let rel = if body { 1.0 } else { st.text.size_em };
    let size = settings.font_size * rel;
    let align = if body {
        match t.align {
            Align::Left => TextAlign::Start,
            Align::Justify => TextAlign::Justify,
        }
    } else {
        st.align
    };
    let follows_body = prev.is_some_and(|p| {
        p.style.role == BlockRole::Body && matches!(p.content, BlockContent::Text { .. })
    });
    let indent_em = match (body, t.paragraph) {
        (true, ParagraphStyle::Indent(em)) if follows_body && !st.break_before => em,
        (true, _) => 0.0,
        (false, _) => st.indent_em.max(0.0) / rel.max(0.01),
    };
    let prefix_text = indent_prefix(indent_em);
    let prefix = prefix_text.len();
    let mut full = prefix_text;
    full.push_str(text);
    let scale = if body {
        1.0 / st.text.size_em.max(0.01)
    } else {
        1.0
    };
    // Body weight from the palette (V4) is applied here so measuring and drawing share it.
    let body_weight = t.body_weight;
    let reader = |mut style: InlineStyle| {
        if style.weight <= 400 && (body || publisher) {
            style.weight = body_weight;
        }
        // The reader's face everywhere unless the book's own formatting is wanted; code stays
        // monospaced.
        if !publisher && style.family != FontFamily::Mono {
            style.family = FontFamily::Body;
        }
        style
    };
    let style = reader(InlineStyle {
        size_em: rel,
        ..st.text
    });
    let mut runs: Vec<Span> = spans
        .iter()
        .map(|s| {
            let mut s = s.clone();
            s.range = s.range.start + prefix..s.range.end + prefix;
            s.style = reader(s.style);
            s.style.size_em *= scale;
            s
        })
        .collect();
    if prefix > 0 {
        runs.insert(
            0,
            Span {
                range: 0..prefix,
                style,
                link: None,
                noteref: false,
            },
        );
    }
    let em = settings.font_size;
    let spacing = spacing(block, body, settings);
    let column = settings.column_width();
    let inset_left = (st.margin_left_em * em).min(column * 0.3);
    let inset_right = (st.margin_right_em * em).min(column * 0.2);
    let line_height = match st.line_height {
        Some(own) if publisher => own.max(1.0),
        _ => t.line_height,
    };
    if !style.small_caps {
        runs = small_capitals(&mut full, runs);
    }
    let hang = (-st.indent_em * em).clamp(0.0, inset_left);
    let paragraph = Paragraph {
        text: full,
        prefix,
        spans: runs,
        size,
        line_height: size * line_height,
        align,
        style,
        inset_left,
        inset_right,
        hang: if body { 0.0 } else { hang },
        letter_spacing: size * t.letter_spacing_em,
        word_spacing: size * (t.word_spacing_em - t.letter_spacing_em).max(0.0),
    };
    Some((paragraph, spacing))
}

/// Size of a small capital, as a share of the text's size.
const SMALL_CAPITAL: f32 = 0.8;

/// Draws runs in small capitals as capitals set small. A letter whose capital takes a different
/// number of bytes stays as it is, so offsets into the text hold.
///
/// Rune gap: OpenType features apply to a whole paragraph, so a run can't ask for `smcp`.
fn small_capitals(text: &mut String, runs: Vec<Span>) -> Vec<Span> {
    let mut out = Vec::with_capacity(runs.len());
    for run in runs {
        let source = text.get(run.range.clone()).unwrap_or_default().to_owned();
        if !run.style.small_caps {
            out.push(run);
            continue;
        }
        let mut pieces: Vec<Span> = Vec::new();
        let mut capitals = String::with_capacity(source.len());
        for (i, c) in source.char_indices() {
            let upper: String = c.to_uppercase().collect();
            let small = c.is_lowercase() && upper.len() == c.len_utf8();
            if small {
                capitals.push_str(&upper);
            } else {
                capitals.push(c);
            }
            let size = run.style.size_em * if small { SMALL_CAPITAL } else { 1.0 };
            let at = run.range.start + i;
            let end = at + c.len_utf8();
            match pieces.last_mut() {
                Some(p) if p.style.size_em.to_bits() == size.to_bits() => p.range.end = end,
                _ => {
                    let mut piece = run.clone();
                    piece.range = at..end;
                    piece.style.size_em = size;
                    piece.style.small_caps = false;
                    pieces.push(piece);
                }
            }
        }
        text.replace_range(run.range, &capitals);
        out.extend(pieces);
    }
    out
}

/// The space above and below a block: the reader's choice for body text, the book's for the rest.
fn spacing(block: &Block, body: bool, settings: &Settings) -> Spacing {
    let em = settings.font_size;
    match settings.typography.paragraph {
        ParagraphStyle::Indent(_) if body => Spacing {
            top: 0.0,
            bottom: 0.0,
        },
        ParagraphStyle::Spaced(lines) if body => Spacing {
            top: 0.0,
            bottom: lines * settings.line_height(),
        },
        _ => Spacing {
            top: block.style.margin_top_em * em,
            bottom: block.style.margin_bottom_em * em,
        },
    }
}

fn indent_prefix(em: f32) -> String {
    if em <= 0.05 {
        return String::new();
    }
    // Whole ems, then sixths of an em, up to 6 em.
    let mut s = String::new();
    let mut left = em.min(6.0);
    while left >= 0.95 {
        s.push(EM_SPACE);
        left -= 1.0;
    }
    while left >= 0.08 {
        s.push(SIXTH_SPACE);
        left -= 1.0 / 6.0;
    }
    s
}

impl Paragraph {
    /// The text of lines `lines` as one string, each line ending in a hard break so the
    /// drawn text breaks exactly where it was measured, with runs re-based onto it.
    pub fn fragment(&self, lines: &[Line]) -> Fragment {
        let mut out = String::new();
        let mut spacing = Vec::new();
        let mut map: Vec<(Range<usize>, usize)> = Vec::new();
        for (i, line) in lines.iter().enumerate() {
            if i > 0 {
                out.push('\n');
            }
            let slice = self.text.get(line.range.clone()).unwrap_or_default();
            let trimmed = if i + 1 < lines.len() {
                slice.trim_end_matches(' ')
            } else {
                slice
            };
            map.push((
                line.range.start..line.range.start + trimmed.len(),
                out.len(),
            ));
            if line.spacing != 0.0 {
                // The last space of each run takes the line's spacing: one per break opportunity.
                let bytes = trimmed.as_bytes();
                for (j, _) in trimmed.match_indices(' ') {
                    if bytes.get(j + 1) != Some(&b' ') {
                        spacing.push((out.len() + j..out.len() + j + 1, line.spacing));
                    }
                }
            }
            if line.tracking > 0.0 {
                let words = tracked(trimmed);
                spacing
                    .extend(words.map(|w| (out.len() + w.start..out.len() + w.end, line.tracking)));
            }
            out.push_str(trimmed);
            if line.hyphen {
                out.push('-');
            }
        }
        let mut spans = Vec::new();
        for s in &self.spans {
            for (src, dst) in &map {
                let start = s.range.start.max(src.start);
                let end = s.range.end.min(src.end);
                if start < end {
                    let mut piece = s.clone();
                    let hyphen = usize::from(
                        end == src.end
                            && out
                                .get(dst + src.len()..)
                                .is_some_and(|t| t.starts_with('-')),
                    );
                    piece.range = dst + (start - src.start)..dst + (end - src.start) + hyphen;
                    spans.push(piece);
                }
            }
        }
        Fragment {
            text: out,
            spans,
            spacing,
            map,
        }
    }

    /// Points added to `line` before byte `to`, between its words and its letters.
    pub fn added(&self, line: &Line, to: usize) -> f32 {
        let text = self.text.get(line.range.start..to).unwrap_or_default();
        let count = |n: usize| f32::from(u16::try_from(n).unwrap_or(u16::MAX));
        // Whether a word is tracked depends on all of it, not only on what's before `to`.
        let whole = self.text.get(line.range.clone()).unwrap_or_default();
        let letters: usize = tracked(whole.trim_end_matches(' '))
            .filter_map(|w| text.get(w.start.min(text.len())..w.end.min(text.len())))
            .map(|w| w.chars().count())
            .sum();
        count(text.matches(' ').count()) * line.spacing + count(letters) * line.tracking
    }

    /// The part of the paragraph from byte `at` on, as a paragraph of its own.
    #[must_use]
    pub fn tail(&self, at: usize) -> Self {
        let spans = self
            .spans
            .iter()
            .filter(|s| s.range.end > at)
            .map(|s| {
                let mut s = s.clone();
                s.range = s.range.start.max(at) - at..s.range.end - at;
                s
            })
            .collect();
        Self {
            text: self.text.get(at..).unwrap_or_default().to_owned(),
            prefix: 0,
            hang: 0.0,
            spans,
            ..self.clone()
        }
    }

    /// A stretch of the block's text as a paragraph of its own: a table cell.
    #[must_use]
    pub fn cut(&self, range: &Range<usize>, align: TextAlign) -> Self {
        let mut cell = self.tail(self.prefix + range.start);
        let len = range.len();
        cell.text.truncate(len);
        cell.spans.retain_mut(|s| {
            s.range.end = s.range.end.min(len);
            s.range.start < s.range.end
        });
        cell.align = align;
        cell
    }

    /// Block byte offset of a paragraph offset.
    pub fn block_offset(&self, at: usize) -> usize {
        at.saturating_sub(self.prefix)
    }
}
