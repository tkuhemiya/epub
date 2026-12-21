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
    /// A font the book carries: an index into [`Chapter::families`].
    Embedded(u16),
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
    /// Keep the block's lines on one page when they fit on one.
    pub keep_together: bool,
    /// The book's own line height as a multiple of the font size, for publisher formatting.
    pub line_height: Option<f32>,
    /// Base style for runs in this block.
    pub text: InlineStyle,
}

/// Which side of the column a floated image sits on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// How wide the book asks an image to be.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum ImageWidth {
    /// Its own size, shrunk to fit.
    #[default]
    Natural,
    Em(f32),
    /// A share of the column.
    Share(f32),
}

/// One cell of a table row: a byte range of the row's text, and the column it starts in.
#[derive(Debug, Clone, PartialEq)]
pub struct Cell {
    pub range: Range<usize>,
    pub column: usize,
    pub span: usize,
    pub align: TextAlign,
}

/// A table row's grid. Each row is one block, so positions, search and highlights work in it as
/// in any text.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Row {
    pub cells: Vec<Cell>,
    /// The table's columns, the same for every row of it.
    pub columns: Vec<Column>,
}

/// What a table column has to hold, in characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Column {
    /// Its longest word, which it can't be narrower than.
    pub word: usize,
    /// Its longest cell, up to a length that wraps well.
    pub cell: usize,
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
        width: ImageWidth,
        float: Option<Side>,
    },
    Rule,
}

/// Where a run of a block's text came from in the XHTML, for EPUB CFIs (DoD H2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    /// First byte in the block's text.
    pub start: usize,
    pub len: usize,
    /// The text node's CFI steps from the root element, such as `/4/2/1`.
    pub path: String,
    /// `(byte from start, UTF-16 offset in the node)` wherever collapsed whitespace makes the
    /// two drift apart; between marks they advance together.
    pub marks: Vec<(usize, usize)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub style: BlockStyle,
    pub content: BlockContent,
    /// The grid, when this block is a table row.
    pub row: Option<Row>,
    pub sources: Vec<Source>,
}

impl Block {
    /// A block that isn't a table row.
    pub fn new(style: BlockStyle, content: BlockContent, sources: Vec<Source>) -> Self {
        Self {
            style,
            content,
            row: None,
            sources,
        }
    }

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
    /// Names of the fonts the book carries; [`FontFamily::Embedded`] indexes them.
    pub families: Vec<String>,
    /// The font files behind `families`.
    pub fonts: Vec<FontFile>,
    /// Drawings written into the chapter itself, by the image path they were given.
    pub drawings: HashMap<String, String>,
}

/// A font file the book's CSS names with `@font-face`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontFile {
    /// Index into [`Chapter::families`].
    pub family: u16,
    /// Where it is in the container.
    pub path: String,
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
