//! The cascade: user-agent sheet, then the book's stylesheets, then style attributes,
//! with !important and specificity, computed down to what the document model needs.

use roxmltree::Node;

use crate::css::{Decl, Stylesheet, parse_declarations};
use crate::model::{Baseline, Decoration, FontFamily, InlineStyle, TextAlign};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Display {
    Block,
    Inline,
    ListItem,
    TableCell,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WhiteSpace {
    #[default]
    Normal,
    Pre,
}

/// Cascade order key: (important, origin, specificity, source order).
type Precedence = (bool, u8, u32, usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Transform {
    #[default]
    None,
    Upper,
    Lower,
    Capitalize,
}

/// Computed values for one element. Lengths are in body em.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Computed {
    // Inherited.
    pub text: InlineStyle,
    pub align: Option<TextAlign>,
    pub indent_em: f32,
    pub white_space: WhiteSpace,
    pub transform: Transform,
    pub hidden: bool,
    // Not inherited.
    pub display: Display,
    pub margin: [f32; 4],
    pub break_before: bool,
    pub out_of_flow: bool,
}

impl Computed {
    pub fn root() -> Self {
        Self {
            text: InlineStyle::default(),
            align: None,
            indent_em: 0.0,
            white_space: WhiteSpace::Normal,
            transform: Transform::None,
            hidden: false,
            display: Display::Block,
            margin: [0.0; 4],
            break_before: false,
            out_of_flow: false,
        }
    }

    fn inherit(parent: &Self) -> Self {
        let mut text = parent.text;
        text.baseline = Baseline::Normal;
        Self {
            text,
            display: Display::Inline,
            margin: [0.0; 4],
            break_before: false,
            out_of_flow: false,
            ..*parent
        }
    }
}

/// All stylesheets that apply to a chapter, in cascade order.
pub struct Styler {
    ua: Stylesheet,
    author: Vec<Stylesheet>,
}

impl Styler {
    pub fn new(author: Vec<Stylesheet>) -> Self {
        Self {
            ua: Stylesheet::parse(include_str!("ua.css")),
            author,
        }
    }

    pub fn compute(&self, node: Node<'_, '_>, parent: &Computed) -> Computed {
        // (important, origin, specificity, order) sorts the cascade.
        let mut matched: Vec<(Precedence, &Decl)> = Vec::new();
        let mut order = 0usize;
        for (origin, sheet) in
            std::iter::once((0u8, &self.ua)).chain(self.author.iter().map(|s| (1u8, s)))
        {
            for rule in &sheet.rules {
                order += 1;
                if let Some(spec) = rule
                    .selectors
                    .iter()
                    .filter(|s| s.matches(node))
                    .map(|s| s.specificity)
                    .max()
                {
                    for d in &rule.decls {
                        matched.push(((d.important, origin, spec, order), d));
                    }
                }
            }
        }
        let inline = node
            .attribute("style")
            .map(parse_declarations)
            .unwrap_or_default();
        for d in &inline {
            order += 1;
            matched.push(((d.important, 2, u32::MAX, order), d));
        }
        matched.sort_by_key(|(k, _)| *k);
        let mut c = Computed::inherit(parent);
        for (_, d) in matched {
            apply(&mut c, parent, d);
        }
        c
    }
}

fn apply(c: &mut Computed, parent: &Computed, d: &Decl) {
    let v = d.value.trim().to_ascii_lowercase();
    let v = v.as_str();
    let size = c.text.size_em;
    match d.name.as_str() {
        "display" => {
            c.display = match v {
                "none" => Display::None,
                "inline" | "inline-block" => Display::Inline,
                "list-item" => Display::ListItem,
                "table-cell" => Display::TableCell,
                _ => Display::Block,
            };
        }
        "font-style" => c.text.italic = matches!(v, "italic" | "oblique"),
        "font-weight" => {
            c.text.weight = match v {
                "bold" | "bolder" => 700,
                "normal" | "lighter" => 400,
                n => n.parse().unwrap_or(c.text.weight),
            };
        }
        "font-variant" | "font-variant-caps" => c.text.small_caps = v.contains("small-caps"),
        "font-size" => {
            if let Some(s) = font_size(v, parent.text.size_em) {
                c.text.size_em = s.clamp(0.4, 4.0);
            }
        }
        "font-family" => c.text.family = family(v),
        "font" => {
            c.text.italic = v.contains("italic");
            if v.contains("bold") {
                c.text.weight = 700;
            }
        }
        "text-decoration" | "text-decoration-line" => {
            c.text.decoration = if v.contains("underline") {
                Decoration::Underline
            } else if v.contains("line-through") {
                Decoration::LineThrough
            } else {
                Decoration::None
            };
        }
        "vertical-align" => {
            c.text.baseline = match v {
                "super" | "top" | "text-top" => Baseline::Super,
                "sub" | "bottom" | "text-bottom" => Baseline::Sub,
                _ => Baseline::Normal,
            };
        }
        "text-align" => {
            c.align = Some(match v {
                "center" => TextAlign::Center,
                "right" | "end" => TextAlign::End,
                "justify" => TextAlign::Justify,
                _ => TextAlign::Start,
            });
        }
        "text-indent" => c.indent_em = length(v, size).unwrap_or(c.indent_em).clamp(-4.0, 6.0),
        "text-transform" => {
            c.transform = match v {
                "uppercase" => Transform::Upper,
                "lowercase" => Transform::Lower,
                "capitalize" => Transform::Capitalize,
                _ => Transform::None,
            };
        }
        "white-space" => {
            c.white_space = if v.starts_with("pre") {
                WhiteSpace::Pre
            } else {
                WhiteSpace::Normal
            };
        }
        "visibility" => c.hidden = v == "hidden",
        "position" => c.out_of_flow = matches!(v, "absolute" | "fixed"),
        "page-break-before" | "break-before" => {
            c.break_before = matches!(v, "always" | "page" | "left" | "right" | "recto" | "verso");
        }
        "margin" => {
            if let Some(m) = margin_shorthand(v, size) {
                c.margin = m;
            }
        }
        "margin-top" => c.margin[0] = clamp_margin(length(v, size).unwrap_or(0.0)),
        "margin-right" => c.margin[1] = clamp_margin(length(v, size).unwrap_or(0.0)),
        "margin-bottom" => c.margin[2] = clamp_margin(length(v, size).unwrap_or(0.0)),
        "margin-left" => c.margin[3] = clamp_margin(length(v, size).unwrap_or(0.0)),
        _ => {}
    }
}

/// `margin: t r b l` with 1–4 values, in body em.
fn margin_shorthand(value: &str, size: f32) -> Option<[f32; 4]> {
    let parts: Vec<f32> = value
        .split_whitespace()
        .map(|p| length(p, size).unwrap_or(0.0))
        .collect();
    let sides = match parts.as_slice() {
        [all] => [*all; 4],
        [vertical, horizontal] => [*vertical, *horizontal, *vertical, *horizontal],
        [top, horizontal, bottom] => [*top, *horizontal, *bottom, *horizontal],
        [top, right, bottom, left, ..] => [*top, *right, *bottom, *left],
        [] => return None,
    };
    Some(sides.map(clamp_margin))
}

const TYPICAL_COLUMN_EM: f32 = 25.0;

fn clamp_margin(em: f32) -> f32 {
    em.clamp(0.0, 5.0)
}

fn family(v: &str) -> FontFamily {
    let generic = v
        .rsplit(',')
        .next()
        .unwrap_or(v)
        .trim()
        .trim_matches(|c| c == '"' || c == '\'');
    match generic {
        "monospace" => FontFamily::Mono,
        "sans-serif" => FontFamily::Sans,
        "serif" => FontFamily::Serif,
        _ if v.contains("mono") || v.contains("courier") => FontFamily::Mono,
        _ => FontFamily::Body,
    }
}

/// A length in body em. Percentages are of the containing block's width, which we don't know
/// here, so they assume a typical phone column of 25 em (4% ≈ 1 em). Font sizes use
/// `font_size` instead, where % is of the parent size.
pub fn length(v: &str, font_em: f32) -> Option<f32> {
    let v = v.trim();
    if v == "0" || v == "auto" {
        return Some(0.0);
    }
    let split = v.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == '+'))?;
    let (num, unit) = v.split_at(split);
    let n: f32 = num.parse().ok()?;
    let em = match unit {
        "em" => n,
        "rem" => n / font_em.max(0.01),
        "ex" | "ch" => n * 0.5,
        "%" => n / 100.0 * TYPICAL_COLUMN_EM / font_em.max(0.01),
        "px" => n / 16.0 / font_em.max(0.01),
        "pt" => n / 12.0 / font_em.max(0.01),
        "cm" => n * 2.36 / font_em.max(0.01),
        "mm" => n * 0.236 / font_em.max(0.01),
        "in" => n * 6.0 / font_em.max(0.01),
        _ => return None,
    };
    Some(em * font_em)
}

fn font_size(v: &str, parent: f32) -> Option<f32> {
    Some(match v {
        "xx-small" => 0.6,
        "x-small" => 0.75,
        "small" => 0.89,
        "medium" | "inherit" | "initial" => 1.0,
        "large" => 1.2,
        "x-large" => 1.5,
        "xx-large" => 2.0,
        "smaller" => parent * 0.83,
        "larger" => parent * 1.2,
        _ => {
            if let Some(n) = v.strip_suffix("rem") {
                return n.trim().parse().ok();
            }
            if let Some(n) = v.strip_suffix("em") {
                return n.trim().parse::<f32>().ok().map(|n| n * parent);
            }
            if let Some(n) = v.strip_suffix('%') {
                return n.trim().parse::<f32>().ok().map(|n| n / 100.0 * parent);
            }
            if let Some(n) = v.strip_suffix("px") {
                return n.trim().parse::<f32>().ok().map(|n| n / 16.0);
            }
            if let Some(n) = v.strip_suffix("pt") {
                return n.trim().parse::<f32>().ok().map(|n| n / 12.0);
            }
            return None;
        }
    })
}

#[cfg(test)]
mod tests {
    use super::length;

    #[test]
    fn lengths_convert_to_body_em() {
        assert_eq!(length("2em", 1.0), Some(2.0));
        assert_eq!(length("2em", 1.5), Some(3.0));
        assert_eq!(length("16px", 1.0), Some(1.0));
        assert_eq!(length("12pt", 2.0), Some(1.0));
        assert_eq!(length("auto", 1.0), Some(0.0));
        assert_eq!(length("4%", 1.0), Some(1.0));
        assert_eq!(length("bogus", 1.0), None);
    }
}
