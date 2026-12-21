//! Folio's document model in Rune's terms: line measuring for the paginator, runs and fonts
//! for drawing. Both go through the same conversion, so drawn lines match measured ones.

use folio_core::Face;
use folio_doc::{Baseline, Decoration, FontFamily, Span, TextAlign};
use folio_layout::{Line, Measure, Paragraph};
use rune::text::{Alignment, RichLayoutOptions, SpanStyle, measure_line_metrics_styled};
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
    reading_style(p, face, f32::from(p.style.weight))
}

/// Like [`base_style`], with `body_weight` used when the publisher asked for regular (DoD V4).
pub fn reading_style(p: &Paragraph, face: Face, body_weight: f32) -> TextStyle {
    let weight = if p.style.weight <= 400 {
        body_weight
    } else {
        f32::from(p.style.weight)
    };
    let mut style = TextStyle {
        family: Family::Named(face.family()),
        ..TextStyle::new(p.size, weight).lh(p.line_height)
    };
    if p.style.italic {
        style = style.italic();
    }
    if p.style.family == FontFamily::Mono {
        style = style.mono();
    }
    style
}

/// OpenType small caps plus a little extra tracking, for chapter openings and Roman numerals.
pub fn small_cap_styles(p: &Paragraph, spans: &[Span]) -> Vec<SpanStyle> {
    let tracking = p.size * 0.04;
    spans
        .iter()
        .filter(|s| s.style.small_caps)
        .map(|s| {
            SpanStyle::new(s.range.start, s.range.end)
                .feature(*b"smcp", 1)
                .letter_spacing(tracking)
        })
        .collect()
}

/// Byte ranges that should draw a strikethrough.
pub fn strike_ranges(spans: &[Span]) -> Vec<(usize, usize)> {
    spans
        .iter()
        .filter(|s| s.style.decoration == Decoration::LineThrough)
        .map(|s| (s.range.start, s.range.end))
        .collect()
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

#[cfg(test)]
mod tests {
    use super::{reading_style, small_cap_styles, strike_ranges};
    use folio_core::Face;
    use folio_doc::{Decoration, InlineStyle, Span, TextAlign};
    use folio_layout::Paragraph;

    fn para(weight: u16, size: f32) -> Paragraph {
        Paragraph {
            text: "Hi".into(),
            prefix: 0,
            spans: Vec::new(),
            size,
            line_height: size * 1.45,
            align: TextAlign::Start,
            style: InlineStyle {
                weight,
                ..InlineStyle::default()
            },
            inset_left: 0.0,
            inset_right: 0.0,
        }
    }

    #[test]
    fn dark_body_weight_is_heavier_than_light() {
        // DoD V4
        let p = para(400, 18.0);
        let light = reading_style(&p, Face::Literata, 400.0);
        let dark = reading_style(&p, Face::Literata, 440.0);
        assert!(dark.weight > light.weight);
        assert!((dark.weight - 440.0).abs() < f32::EPSILON);
    }

    #[test]
    fn headings_keep_their_own_weight() {
        let p = para(700, 18.0);
        assert!((reading_style(&p, Face::Literata, 440.0).weight - 700.0).abs() < f32::EPSILON);
    }

    #[test]
    fn small_caps_turn_on_smcp_with_tracking() {
        let p = para(400, 20.0);
        let spans = [Span {
            range: 0..2,
            style: InlineStyle {
                small_caps: true,
                ..InlineStyle::default()
            },
            link: None,
            noteref: false,
        }];
        let styles = small_cap_styles(&p, &spans);
        assert_eq!(styles.len(), 1);
        assert_eq!(styles[0].span_features(), &[(*b"smcp", 1)]);
        assert!((styles[0].span_letter_spacing().unwrap_or(0.0) - 0.8).abs() < 0.01);
    }

    #[test]
    fn line_through_becomes_a_strike_range() {
        let spans = [Span {
            range: 1..4,
            style: InlineStyle {
                decoration: Decoration::LineThrough,
                ..InlineStyle::default()
            },
            link: None,
            noteref: false,
        }];
        assert_eq!(strike_ranges(&spans), [(1, 4)]);
    }
}
