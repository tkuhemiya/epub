//! Folio's document model in Rune's terms: line measuring for the paginator, runs and fonts
//! for drawing. Both go through the same conversion, so drawn lines match measured ones.

use folio_core::Face;
use folio_doc::{Baseline, Decoration, FontFamily, Span, TextAlign};
use folio_layout::{Line, Measure, Paragraph};
use rune::text::{Alignment, RichLayoutOptions, measure_line_metrics_styled};
use rune::tok::TextStyle;
use rune::{Color, Family};

/// Measures with Rune's text engine on this thread, in the reader's face.
pub struct RuneMeasure(pub Face);

impl Measure for RuneMeasure {
    fn lines(&mut self, p: &Paragraph, width: f32) -> Vec<Line> {
        let spans = runs(p, &p.spans, None);
        let options = RichLayoutOptions::new().align(alignment(p.align));
        measure_line_metrics_styled(&p.text, &spans, base_style(p, self.0), Some(width), options)
            .into_iter()
            .map(|m| Line {
                range: m.range,
                top: m.block_min,
                bottom: m.block_max,
            })
            .collect()
    }
}

pub fn alignment(a: TextAlign) -> Alignment {
    match a {
        TextAlign::Start | TextAlign::Justify => Alignment::Start,
        TextAlign::Center => Alignment::Center,
        TextAlign::End => Alignment::End,
    }
}

/// The paragraph's font. Book text is set in the reader's face, whatever the publisher asked
/// for (T14); only code keeps its monospace.
pub fn base_style(p: &Paragraph, face: Face) -> TextStyle {
    let mut style = TextStyle {
        family: Family::Named(face.family()),
        ..TextStyle::new(p.size, f32::from(p.style.weight)).lh(p.line_height)
    };
    if p.style.italic {
        style = style.italic();
    }
    if p.style.family == FontFamily::Mono {
        style = style.mono();
    }
    style
}

/// Rune spans for runs of a paragraph. `ink` colours links and decorations when drawing.
pub fn runs(p: &Paragraph, spans: &[Span], ink: Option<Color>) -> Vec<rune::Span> {
    let body = p.size / p.style.size_em.max(0.01);
    spans
        .iter()
        .map(|s| {
            let st = &s.style;
            let mut r = rune::Span::new(s.range.start, s.range.end);
            if st.weight != p.style.weight {
                r = r.weight(f32::from(st.weight));
            }
            if st.italic {
                r = r.italic();
            }
            if st.family == FontFamily::Mono {
                r = r.mono();
            }
            let size = body * st.size_em;
            if (size - p.size).abs() > 0.01 {
                r = r.size(size);
            }
            if let Some(ink) = ink
                && (st.decoration == Decoration::Underline || (s.link.is_some() && !s.noteref))
            {
                r = r.underline(ink.alpha(0.45));
            }
            r
        })
        .collect()
}

/// Vertical shifts for superscript and subscript runs, in points.
pub fn baseline_shifts(p: &Paragraph, spans: &[Span]) -> Vec<(std::ops::Range<usize>, f32)> {
    spans
        .iter()
        .filter_map(|s| match s.style.baseline {
            Baseline::Super => Some((s.range.clone(), p.size * 0.35)),
            Baseline::Sub => Some((s.range.clone(), -p.size * 0.2)),
            Baseline::Normal => None,
        })
        .collect()
}
