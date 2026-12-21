//! Filling pages with blocks: vertical margins, page breaks, orphans and widows, headings kept
//! with what follows them.

use folio_doc::{BlockContent, BlockRole, Chapter, Position, TextAlign};

use crate::Settings;
use crate::justify::justify;
use crate::paragraph::{Fragment, Line, Measure, Paragraph, prepare};

#[derive(Debug, Clone, PartialEq)]
pub enum ItemKind {
    /// Lines `first..last` of the block's paragraph.
    Text {
        first: usize,
        last: usize,
    },
    Image {
        path: String,
        alt: String,
    },
    Rule,
}

/// Something drawn on a page, positioned in the text column.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub block: usize,
    pub kind: ItemKind,
    /// Top, from the top of the column.
    pub y: f32,
    pub height: f32,
    /// Left inset within the column, and the width drawn.
    pub x: f32,
    pub width: f32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Page {
    pub items: Vec<Item>,
    /// The first position shown on the page.
    pub start: Position,
}

/// A paginated chapter.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub settings: Settings,
    pub paragraphs: Vec<Option<Paragraph>>,
    pub lines: Vec<Vec<Line>>,
    pub pages: Vec<Page>,
}

impl Layout {
    /// The page showing `pos` (N3: positions, not page numbers, are what we store).
    pub fn page_of(&self, pos: Position) -> usize {
        self.pages
            .partition_point(|p| p.start <= pos)
            .saturating_sub(1)
    }

    /// What to draw for a text item, and the paragraph it comes from.
    pub fn fragment(&self, item: &Item) -> Option<(&Paragraph, Fragment)> {
        let ItemKind::Text { first, last } = item.kind else {
            return None;
        };
        let paragraph = self.paragraphs.get(item.block)?.as_ref()?;
        let lines = self.lines.get(item.block)?.get(first..last)?;
        Some((paragraph, paragraph.fragment(lines)))
    }
}

struct Filler {
    height: f32,
    pages: Vec<Page>,
    current: Page,
    /// Where each item on the current page starts, so a carried heading can start its page.
    starts: Vec<Position>,
    y: f32,
    gap: f32,
}

impl Filler {
    fn is_empty(&self) -> bool {
        self.current.items.is_empty()
    }

    fn room(&self) -> f32 {
        self.height - self.y - if self.is_empty() { 0.0 } else { self.gap }
    }

    /// Starts a new page, carrying a trailing heading along so it stays with its text.
    fn break_page(&mut self, blocks_role: impl Fn(usize) -> BlockRole) {
        let mut carried = Vec::new();
        while self.current.items.len() > 1
            && self
                .current
                .items
                .last()
                .is_some_and(|i| matches!(blocks_role(i.block), BlockRole::Heading(_)))
        {
            carried.extend(self.current.items.pop().zip(self.starts.pop()));
        }
        self.starts.clear();
        let done = std::mem::take(&mut self.current);
        if !done.items.is_empty() {
            self.pages.push(done);
        }
        self.y = 0.0;
        self.gap = 0.0;
        for (mut item, start) in carried.into_iter().rev() {
            if self.current.items.is_empty() {
                self.current.start = start;
            }
            item.y = self.y;
            self.y += item.height;
            self.current.items.push(item);
            self.starts.push(start);
        }
    }

    fn place(&mut self, start: Position, mut item: Item) {
        if self.is_empty() {
            self.current.start = start;
        } else {
            self.y += self.gap;
        }
        item.y = self.y;
        self.y += item.height;
        self.current.items.push(item);
        self.starts.push(start);
    }
}

/// Paginates `chapter`. `image_size` gives an image's pixel size by its path in the book.
pub fn paginate(
    chapter: &Chapter,
    settings: &Settings,
    measure: &mut dyn Measure,
    image_size: &dyn Fn(&str) -> Option<(f32, f32)>,
) -> Layout {
    let width = settings.column_width();
    let mut f = Filler {
        height: settings.column_height(),
        pages: Vec::new(),
        current: Page::default(),
        starts: Vec::new(),
        y: 0.0,
        gap: 0.0,
    };
    let mut paragraphs = Vec::with_capacity(chapter.blocks.len());
    let mut all_lines = Vec::with_capacity(chapter.blocks.len());
    let role = |i: usize| {
        chapter
            .blocks
            .get(i)
            .map_or(BlockRole::Body, |b| b.style.role)
    };
    let em = settings.font_size;

    for (index, block) in chapter.blocks.iter().enumerate() {
        let prev = index.checked_sub(1).and_then(|i| chapter.blocks.get(i));
        let mut lines = Vec::new();
        let mut paragraph = None;
        if block.style.break_before && !f.is_empty() {
            f.break_page(role);
        }
        match &block.content {
            BlockContent::Text { .. } => {
                let Some((para, spacing)) = prepare(block, prev, settings) else {
                    continue;
                };
                let inner = (width - para.inset_left - para.inset_right).max(width * 0.5);
                lines = break_lines(&para, inner, measure);
                f.gap = f.gap.max(spacing.top);
                place_lines(&mut f, &para, &lines, index, inner, role);
                f.gap = spacing.bottom;
                paragraph = Some(para);
            }
            BlockContent::Image { path, alt } => {
                let (w, h) = image_size(path).unwrap_or((width, width * 0.6));
                let scale = (width / w.max(1.0)).min(f.height / h.max(1.0)).min(1.0);
                let (w, h) = (w * scale, h * scale);
                f.gap = f.gap.max(block.style.margin_top_em * em);
                if h > f.room() && !f.is_empty() {
                    f.break_page(role);
                }
                let kind = ItemKind::Image {
                    path: path.clone(),
                    alt: alt.clone(),
                };
                f.place(
                    Position {
                        block: index,
                        byte: 0,
                    },
                    Item {
                        block: index,
                        kind,
                        y: 0.0,
                        height: h,
                        x: (width - w) / 2.0,
                        width: w,
                    },
                );
                f.gap = block.style.margin_bottom_em * em;
            }
            BlockContent::Rule => {
                f.gap = f.gap.max(block.style.margin_top_em * em);
                if em > f.room() && !f.is_empty() {
                    f.break_page(role);
                }
                f.place(
                    Position {
                        block: index,
                        byte: 0,
                    },
                    Item {
                        block: index,
                        kind: ItemKind::Rule,
                        y: 0.0,
                        height: em,
                        x: width * 0.3,
                        width: width * 0.4,
                    },
                );
                f.gap = block.style.margin_bottom_em * em;
            }
        }
        paragraphs.push(paragraph);
        all_lines.push(lines);
    }
    let last = std::mem::take(&mut f.current);
    if !last.items.is_empty() || f.pages.is_empty() {
        f.pages.push(last);
    }
    Layout {
        settings: *settings,
        paragraphs,
        lines: all_lines,
        pages: f.pages,
    }
}

/// The paragraph's lines at `width`: as measured, or justified total-fit (T7).
fn break_lines(para: &Paragraph, width: f32, measure: &mut dyn Measure) -> Vec<Line> {
    let lines = measure.lines(para, width);
    if para.align == TextAlign::Justify {
        justify(para, lines, width, measure)
    } else {
        lines
    }
}

fn place_lines(
    f: &mut Filler,
    para: &Paragraph,
    lines: &[Line],
    block: usize,
    width: f32,
    role: impl Fn(usize) -> BlockRole + Copy,
) {
    let mut first = 0;
    while first < lines.len() {
        let room = f.room();
        let top = lines[first].top;
        let fits = lines[first..]
            .iter()
            .take_while(|l| l.bottom - top <= room + 0.01)
            .count();
        let remaining = lines.len() - first;
        let mut n = fits.min(remaining);
        if n < remaining {
            // Widow: never leave a single line for the next page.
            if remaining - n == 1 && n >= 2 {
                n -= 1;
            }
            // Orphan: never leave a paragraph's first line alone at the bottom.
            if first == 0 && n == 1 && remaining > 1 {
                n = 0;
            }
            if n == 0 && f.is_empty() {
                n = fits.max(1);
            }
        }
        if n > 0 {
            let last = first + n;
            let height = lines[last - 1].bottom - lines[first].top;
            let start = Position {
                block,
                byte: para.block_offset(lines[first].range.start),
            };
            let kind = ItemKind::Text { first, last };
            f.place(
                start,
                Item {
                    block,
                    kind,
                    y: 0.0,
                    height,
                    x: para.inset_left,
                    width,
                },
            );
            first = last;
        }
        if first < lines.len() {
            f.break_page(role);
        }
    }
}
