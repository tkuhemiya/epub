//! A block's text prepared for measuring and drawing, with the reader's settings applied.

use std::ops::Range;

use folio_core::{Align, ParagraphStyle};
use folio_doc::{Block, BlockContent, BlockRole, InlineStyle, Span, TextAlign};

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
}

/// A measured visual line, in paragraph coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    /// Byte range in [`Paragraph::text`], without the trailing newline.
    pub range: Range<usize>,
    pub top: f32,
    pub bottom: f32,
    /// Points added to each space on a justified line (negative: taken away); 0 when ragged.
    pub spacing: f32,
}

/// Breaks a paragraph into lines at a width. Implemented over Rune's text engine by the app,
/// and by a fixed-advance fake in tests.
pub trait Measure {
    fn lines(&mut self, paragraph: &Paragraph, width: f32) -> Vec<Line>;
    /// The advance of `range` of the paragraph's text, set on one line in its own styles.
    fn width(&mut self, paragraph: &Paragraph, range: Range<usize>) -> f32;
}

/// What to draw for some lines of a paragraph.
#[derive(Debug, Clone, PartialEq)]
pub struct Fragment {
    /// The lines' text, each ending in a hard break so it breaks where it was measured.
    pub text: String,
    /// Runs re-based onto `text`.
    pub spans: Vec<Span>,
    /// Spaces of justified lines and the points each one grows by.
    pub spacing: Vec<(Range<usize>, f32)>,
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
    let body = st.role == BlockRole::Body;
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
    let mut style = InlineStyle {
        size_em: rel,
        ..st.text
    };
    if body && style.weight <= 400 {
        style.weight = body_weight;
    }
    let mut runs: Vec<Span> = spans
        .iter()
        .map(|s| {
            let mut s = s.clone();
            s.range = s.range.start + prefix..s.range.end + prefix;
            s.style.size_em *= scale;
            if body && s.style.weight <= 400 {
                s.style.weight = body_weight;
            }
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
    let spacing = if body {
        match t.paragraph {
            ParagraphStyle::Indent(_) => Spacing {
                top: 0.0,
                bottom: 0.0,
            },
            ParagraphStyle::Spaced(lines) => Spacing {
                top: 0.0,
                bottom: lines * settings.line_height(),
            },
        }
    } else {
        Spacing {
            top: st.margin_top_em * em,
            bottom: st.margin_bottom_em * em,
        }
    };
    let column = settings.column_width();
    let inset_left = (st.margin_left_em * em).min(column * 0.3);
    let inset_right = (st.margin_right_em * em).min(column * 0.2);
    let paragraph = Paragraph {
        text: full,
        prefix,
        spans: runs,
        size,
        line_height: size * t.line_height,
        align,
        style,
        inset_left,
        inset_right,
    };
    Some((paragraph, spacing))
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
            out.push_str(trimmed);
        }
        let mut spans = Vec::new();
        for s in &self.spans {
            for (src, dst) in &map {
                let start = s.range.start.max(src.start);
                let end = s.range.end.min(src.end);
                if start < end {
                    let mut piece = s.clone();
                    piece.range = dst + (start - src.start)..dst + (end - src.start);
                    spans.push(piece);
                }
            }
        }
        Fragment {
            text: out,
            spans,
            spacing,
        }
    }

    /// Block byte offset of a paragraph offset.
    pub fn block_offset(&self, at: usize) -> usize {
        at.saturating_sub(self.prefix)
    }
}
