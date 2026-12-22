//! Turns an EPUB chapter (XHTML plus its CSS) into Folio's document model (DoD L1–L3, T14).
//!
//! The model keeps what reading needs: paragraphs of styled runs, headings, images, rules,
//! anchors for links, and footnotes kept aside for popups. Publisher CSS is applied for the
//! supported subset (see `docs/CSS.md`, DoD L2); the reader's own settings are applied later, at layout.

mod build;
mod cfi;
mod css;
mod flow;
mod model;
mod path;
mod selector;
mod style;
mod table;

pub use cfi::{book_cfi, chapter_of_cfi};
pub use css::Stylesheet;
pub use model::{
    Baseline, Block, BlockContent, BlockRole, BlockStyle, Cell, Chapter, Column, Decoration,
    FontFamily, FontFile, ImageWidth, InlineStyle, Position, Row, Side, Source, Span, TextAlign,
};

/// Why a chapter couldn't be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocError(pub String);

impl std::fmt::Display for DocError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "chapter is not valid XHTML: {}", self.0)
    }
}

impl std::error::Error for DocError {}

/// How styles are treated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Styling {
    /// Apply the book's CSS (the supported subset).
    #[default]
    Publisher,
    /// Ignore the book's CSS: our defaults only (DoD L3, the "plain" fallback).
    Plain,
}

/// Parses one chapter. `path` is its location in the container; `load` returns the text of
/// another resource (its stylesheets) by container path.
///
/// # Errors
/// When the XHTML isn't well-formed XML even after the usual repairs.
pub fn parse_chapter(
    xhtml: &str,
    path: &str,
    styling: Styling,
    load: &mut dyn FnMut(&str) -> Option<String>,
) -> Result<Chapter, DocError> {
    let source = repair(xhtml);
    let options = roxmltree::ParsingOptions {
        allow_dtd: true,
        ..roxmltree::ParsingOptions::default()
    };
    let doc = roxmltree::Document::parse_with_options(&source, options)
        .map_err(|e| DocError(e.to_string()))?;
    let mut sheets = Vec::new();
    let mut fonts = BookFonts::default();
    if styling == Styling::Publisher {
        for node in doc.descendants().filter(roxmltree::Node::is_element) {
            match node.tag_name().name() {
                "link"
                    if node
                        .attribute("rel")
                        .is_some_and(|r| r.to_ascii_lowercase().contains("stylesheet")) =>
                {
                    if let Some(href) = node.attribute("href") {
                        let at = path::resolve(path, href);
                        if let Some(css) = load(&at) {
                            let sheet = Stylesheet::parse(&css);
                            fonts.add(&sheet, &at);
                            sheets.push(sheet);
                        }
                    }
                }
                "style" => {
                    let sheet = Stylesheet::parse(node.text().unwrap_or_default());
                    fonts.add(&sheet, path);
                    sheets.push(sheet);
                }
                _ => {}
            }
        }
    }
    let styler = style::Styler::new(sheets, fonts.families.clone(), styling == Styling::Plain);
    let mut chapter = build::Builder::new(&styler, path).build(doc.root_element());
    chapter.families = fonts.families;
    chapter.fonts = fonts.files;
    Ok(chapter)
}

/// The book's `@font-face` rules, gathered over its stylesheets.
#[derive(Default)]
struct BookFonts {
    families: Vec<String>,
    files: Vec<FontFile>,
}

impl BookFonts {
    /// Adds a sheet's fonts; their files are relative to `base`, the sheet's own path.
    fn add(&mut self, sheet: &Stylesheet, base: &str) {
        for face in &sheet.faces {
            let value = |name: &str| {
                face.iter()
                    .find(|d| d.name == name)
                    .map(|d| d.value.as_str())
            };
            let (Some(name), Some(src)) = (value("font-family"), value("src").and_then(css::url))
            else {
                continue;
            };
            let name = name.trim().trim_matches(['"', '\'']);
            let known = self
                .families
                .iter()
                .position(|f| f.eq_ignore_ascii_case(name));
            let index = known.unwrap_or_else(|| {
                self.families.push(name.to_owned());
                self.families.len() - 1
            });
            let Ok(family) = u16::try_from(index) else {
                return;
            };
            self.files.push(FontFile {
                family,
                path: path::resolve(base, src),
            });
        }
    }
}

/// HTML named entities XML doesn't know, and their characters.
const ENTITIES: &[(&str, &str)] = &[
    ("&nbsp;", "\u{a0}"),
    ("&mdash;", "—"),
    ("&ndash;", "–"),
    ("&hellip;", "…"),
    ("&lsquo;", "‘"),
    ("&rsquo;", "’"),
    ("&ldquo;", "“"),
    ("&rdquo;", "”"),
    ("&copy;", "©"),
    ("&eacute;", "é"),
    ("&egrave;", "è"),
    ("&aacute;", "á"),
    ("&agrave;", "à"),
    ("&uuml;", "ü"),
    ("&ouml;", "ö"),
    ("&auml;", "ä"),
    ("&ccedil;", "ç"),
    ("&pound;", "£"),
    ("&deg;", "°"),
    ("&middot;", "·"),
    ("&times;", "×"),
    ("&frac12;", "½"),
    ("&shy;", "\u{ad}"),
    ("&thinsp;", "\u{2009}"),
    ("&emsp;", "\u{2003}"),
];

/// Replaces HTML named entities that XML doesn't know with their characters.
fn repair(src: &str) -> std::borrow::Cow<'_, str> {
    if !src.contains('&') {
        return std::borrow::Cow::Borrowed(src);
    }
    let mut out = src.to_owned();
    for (from, to) in ENTITIES {
        if out.contains(from) {
            out = out.replace(from, to);
        }
    }
    std::borrow::Cow::Owned(out)
}

#[cfg(test)]
mod tests;
