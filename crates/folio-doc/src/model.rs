//! The document model a chapter becomes: blocks of styled text, images and rules.
//! Lengths are in em of the book's body text, so the reader's size setting scales everything.

use std::collections::HashMap;
use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextAlign {
    #[default]
    Start,
    Center,
    End,
    Justify,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Baseline {
    #[default]
    Normal,
    Super,
    Sub,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Decoration {
    #[default]
    None,
    Underline,
    LineThrough,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FontFamily {
    /// The reader's chosen font.
    #[default]
    Body,
    Serif,
    Sans,
    Mono,
}

/// How a run of text looks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InlineStyle {
    /// Size relative to body text.
    pub size_em: f32,
    pub weight: u16,
    pub italic: bool,
    pub small_caps: bool,
    pub decoration: Decoration,
    pub baseline: Baseline,
    pub family: FontFamily,
}

impl Default for InlineStyle {
    fn default() -> Self {
        Self {
            size_em: 1.0,
            weight: 400,
            italic: false,
            small_caps: false,
            decoration: Decoration::None,
            baseline: Baseline::Normal,
            family: FontFamily::Body,
        }
    }
}

/// A styled byte range of a text block. Spans cover the text with no gaps.
#[derive(Debug, Clone, PartialEq)]
pub struct Span {
    pub range: Range<usize>,
    pub style: InlineStyle,
    /// Resolved link target (`path#fragment` inside the book, or an external URL).
    pub link: Option<String>,
    /// True for footnote references (`epub:type="noteref"`), which open in a popup (DoD N7).
    pub noteref: bool,
}

/// What kind of block this is, as far as the reader's settings are concerned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BlockRole {
    /// Ordinary body paragraph: the reader's indent / spacing / alignment apply (T7, T9).
    #[default]
    Body,
    Heading(u8),
    /// Anything with publisher alignment or layout worth keeping (centred, verse, lists, tables).
    Styled,
    Pre,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BlockStyle {
    pub role: BlockRole,
    pub align: TextAlign,
    pub indent_em: f32,
    pub margin_top_em: f32,
    pub margin_bottom_em: f32,
    pub margin_left_em: f32,
    pub margin_right_em: f32,
    pub break_before: bool,
    /// Base style for runs in this block.
    pub text: InlineStyle,
}

#[derive(Debug, Clone, PartialEq)]
pub enum BlockContent {
    Text {
        text: String,
        spans: Vec<Span>,
    },
    /// An image, by its path inside the book.
    Image {
        path: String,
        alt: String,
    },
    Rule,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub style: BlockStyle,
    pub content: BlockContent,
}

impl Block {
    pub fn text(&self) -> Option<&str> {
        match &self.content {
            BlockContent::Text { text, .. } => Some(text),
            _ => None,
        }
    }
}

/// A position in a chapter: a block and a byte offset into its text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Position {
    pub block: usize,
    pub byte: usize,
}

/// One spine item, ready to lay out.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Chapter {
    pub blocks: Vec<Block>,
    /// Element ids, for links and the table of contents.
    pub anchors: HashMap<String, Position>,
    /// Footnotes and endnotes kept out of the flow, by id (DoD N7).
    pub notes: HashMap<String, Vec<Block>>,
    pub title: Option<String>,
}

impl Chapter {
    /// Total characters of text, for progress and time-left estimates.
    pub fn char_count(&self) -> usize {
        self.blocks
            .iter()
            .filter_map(Block::text)
            .map(|t| t.chars().count())
            .sum()
    }
}
