//! The cascade: user-agent sheet, then the book's stylesheets, then style attributes,
//! with !important and specificity, computed down to what the document model needs.

use roxmltree::Node;

use crate::css::{Decl, Stylesheet, parse_declarations};
use crate::model::{Baseline, Decoration, FontFamily, ImageWidth, InlineStyle, Side, TextAlign};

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

/// What a book's `rem` and 16 `px` come to, in body em.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Units {
    rem: f32,
    px16: f32,
}

/// Computed values for one element. Lengths are in body em.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is one CSS property that is either on or off"
)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Computed {
    // Inherited.
    pub text: InlineStyle,
    pub align: Option<TextAlign>,
    pub indent_em: f32,
    pub white_space: WhiteSpace,
    pub transform: Transform,
    pub hidden: bool,
    pub line_height: Option<f32>,
    pub units: Units,
    // Not inherited.
    pub display: Display,
    pub margin: [f32; 4],
    pub padding: [f32; 4],
    pub width: ImageWidth,
    pub float: Option<Side>,
    pub break_before: bool,
    pub break_after: bool,
    pub keep_together: bool,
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
            line_height: None,
            units: Units {
                rem: 1.0,
                px16: 1.0,
            },
            display: Display::Block,
            margin: [0.0; 4],
            padding: [0.0; 4],
            width: ImageWidth::Natural,
            float: None,
            break_before: false,
            break_after: false,
            keep_together: false,
            out_of_flow: false,
        }
    }

    /// As the `html` element, whose text size is what the book calls 1 rem.
    pub fn as_html(mut self) -> Self {
        self.units.rem = self.text.size_em;
        self
    }

    /// As the `body` element. Whatever size the book gives it is the reader's size (T1), so a
    /// book that shrinks the root to count in tens, or likes its text small, changes nothing.
    pub fn as_body(mut self) -> Self {
        let own = self.text.size_em;
        self.text.size_em = 1.0;
        self.indent_em /= own;
        self.margin = self.margin.map(|m| m / own);
        self.padding = self.padding.map(|p| p / own);
        self.units.rem /= own;
        self.units.px16 /= own;
        self
    }

    fn inherit(parent: &Self) -> Self {
        let mut text = parent.text;
        text.baseline = Baseline::Normal;
        Self {
            text,
            display: Display::Inline,
            margin: [0.0; 4],
            padding: [0.0; 4],
            width: ImageWidth::Natural,
            float: None,
            break_before: false,
            break_after: false,
            keep_together: false,
            out_of_flow: false,
            ..*parent
        }
    }

    /// Margin and padding together, clockwise from the top. Folio draws no borders or
    /// backgrounds, so the two look the same.
    pub fn space(&self) -> [f32; 4] {
        std::array::from_fn(|i| self.margin[i] + self.padding[i])
    }
}

/// All stylesheets that apply to a chapter, in cascade order.
pub struct Styler {
    ua: Stylesheet,
    author: Vec<Stylesheet>,
    /// Names of the book's own fonts.
    families: Vec<String>,
    /// Plain mode: `style` attributes are ignored too (DoD L3).
    plain: bool,
}

impl Styler {
    pub fn new(author: Vec<Stylesheet>, families: Vec<String>, plain: bool) -> Self {
        Self {
            ua: Stylesheet::parse(include_str!("ua.css")),
            author,
            families,
            plain,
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
            .filter(|_| !self.plain)
            .map(parse_declarations)
            .unwrap_or_default();
        for d in &inline {
            order += 1;
            matched.push(((d.important, 2, u32::MAX, order), d));
        }
        matched.sort_by_key(|(k, _)| *k);
        let mut c = Computed::inherit(parent);
        for (_, d) in matched {
            apply(&mut c, parent, d, &self.families);
        }
        c
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "one arm per supported property: the list in docs/CSS.md, readable in one place"
)]
fn apply(c: &mut Computed, parent: &Computed, d: &Decl, families: &[String]) {
    let v = d.value.trim().to_ascii_lowercase();
    let v = v.as_str();
    let size = c.text.size_em;
    let length = |v: &str| length(v, size, c.units);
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
            if let Some(s) = font_size(v, parent.text.size_em, c.units) {
                c.text.size_em = s.clamp(0.4, 4.0);
            }
        }
        "font-family" => c.text.family = family(v, families),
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
        "text-indent" => c.indent_em = length(v).unwrap_or(c.indent_em).clamp(-4.0, 6.0),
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
        "page-break-after" | "break-after" => {
            c.break_after = matches!(v, "always" | "page" | "left" | "right" | "recto" | "verso");
        }
        "page-break-inside" | "break-inside" => {
            c.keep_together = matches!(v, "avoid" | "avoid-page");
        }
        "line-height" => c.line_height = line_height(v),
        "float" => {
            c.float = match v {
                "left" => Some(Side::Left),
                "right" => Some(Side::Right),
                _ => None,
            };
        }
        "width" => {
            c.width = match v.strip_suffix('%').map(str::parse::<f32>) {
                Some(Ok(n)) if n > 0.0 => ImageWidth::Share((n / 100.0).min(1.0)),
                _ => length(v)
                    .filter(|em| *em > 0.0)
                    .map_or(ImageWidth::Natural, ImageWidth::Em),
            };
        }
        "margin" => {
            if let Some(m) = box_shorthand(v, length) {
                c.margin = m;
            }
        }
        "padding" => {
            if let Some(p) = box_shorthand(v, length) {
                c.padding = p;
            }
        }
        "padding-top" => c.padding[0] = clamp_margin(length(v).unwrap_or(0.0)),
        "padding-right" => c.padding[1] = clamp_margin(length(v).unwrap_or(0.0)),
        "padding-bottom" => c.padding[2] = clamp_margin(length(v).unwrap_or(0.0)),
        "padding-left" => c.padding[3] = clamp_margin(length(v).unwrap_or(0.0)),
        "margin-top" => c.margin[0] = clamp_margin(length(v).unwrap_or(0.0)),
        "margin-right" => c.margin[1] = clamp_margin(length(v).unwrap_or(0.0)),
        "margin-bottom" => c.margin[2] = clamp_margin(length(v).unwrap_or(0.0)),
        "margin-left" => c.margin[3] = clamp_margin(length(v).unwrap_or(0.0)),
        _ => {}
    }
}

/// A line height as a multiple of the font size. `normal` and nonsense leave it to the reader.
fn line_height(v: &str) -> Option<f32> {
    let n = if let Some(p) = v.strip_suffix('%') {
        p.parse::<f32>().ok()? / 100.0
    } else if let Some(em) = v.strip_suffix("em") {
        em.parse().ok()?
    } else {
        v.parse().ok()?
    };
    Some(n.clamp(1.0, 2.5))
}

/// `margin` or `padding: t r b l` with 1–4 values, in body em.
fn box_shorthand(value: &str, length: impl Fn(&str) -> Option<f32>) -> Option<[f32; 4]> {
    let parts: Vec<f32> = value
        .split_whitespace()
        .map(|p| length(p).unwrap_or(0.0))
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

fn family(v: &str, embedded: &[String]) -> FontFamily {
    let own = v.split(',').find_map(|name| {
        let name = name.trim().trim_matches(['"', '\'']);
        embedded.iter().position(|f| f.eq_ignore_ascii_case(name))
    });
    if let Some(i) = own.and_then(|i| u16::try_from(i).ok()) {
        return FontFamily::Embedded(i);
    }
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
fn length(v: &str, font_em: f32, units: Units) -> Option<f32> {
    let v = v.trim();
    if v == "0" || v == "auto" {
        return Some(0.0);
    }
    let split = v.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == '+'))?;
    let (num, unit) = v.split_at(split);
    let n: f32 = num.parse().ok()?;
    Some(match unit {
        "em" => n * font_em,
        "rem" => n * units.rem,
        "ex" | "ch" => n * 0.5 * font_em,
        "%" => n / 100.0 * TYPICAL_COLUMN_EM,
        "px" => n / 16.0 * units.px16,
        "pt" => n / 12.0 * units.px16,
        "cm" => n * 2.36 * units.px16,
        "mm" => n * 0.236 * units.px16,
        "in" => n * 6.0 * units.px16,
        _ => return None,
    })
}

fn font_size(v: &str, parent: f32, units: Units) -> Option<f32> {
    let number = |n: &str| n.trim().parse::<f32>().ok();
    Some(match v {
        "xx-small" => 0.6 * units.px16,
        "x-small" => 0.75 * units.px16,
        "small" => 0.89 * units.px16,
        "medium" | "initial" => units.px16,
        "large" => 1.2 * units.px16,
        "x-large" => 1.5 * units.px16,
        "xx-large" => 2.0 * units.px16,
        "inherit" => parent,
        "smaller" => parent * 0.83,
        "larger" => parent * 1.2,
        _ => {
            if let Some(n) = v.strip_suffix("rem") {
                return number(n).map(|n| n * units.rem);
            }
            if let Some(n) = v.strip_suffix("em") {
                return number(n).map(|n| n * parent);
            }
            if let Some(n) = v.strip_suffix('%') {
                return number(n).map(|n| n / 100.0 * parent);
            }
            if let Some(n) = v.strip_suffix("px") {
                return number(n).map(|n| n / 16.0 * units.px16);
            }
            if let Some(n) = v.strip_suffix("pt") {
                return number(n).map(|n| n / 12.0 * units.px16);
            }
            return None;
        }
    })
}

#[cfg(test)]
mod tests {
    use super::Units;

    fn length(v: &str, font_em: f32) -> Option<f32> {
        let units = Units {
            rem: 1.0,
            px16: 1.0,
        };
        super::length(v, font_em, units)
    }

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
