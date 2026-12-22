//! Laying a chapter out block by block: paragraphs, pictures, rules and table rows, with orphans
//! and widows avoided. How pages fill is in `filler.rs`.

use folio_doc::{Block, BlockContent, BlockRole, Chapter, ImageWidth, Position, Side};

use crate::Settings;
use crate::breaker::break_lines;
use crate::filler::{Beside, Filler};
use crate::paragraph::{Fragment, Line, Measure, Paragraph, prepare};

/// Space between a floated picture and the text beside it, in em.
const GUTTER: f32 = 0.8;
/// A floated picture takes at most this share of the column.
const FLOAT_MOST: f32 = 0.6;
/// Text needs at least this much room beside a picture, in em; else it goes below.
const BESIDE_LEAST: f32 = 7.0;

#[derive(Debug, Clone, PartialEq)]
pub enum ItemKind {
    /// Lines `first..last` of a run of text.
    Text {
        run: usize,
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

/// Text laid out at one width: a paragraph, the part of one beside a picture, or a table cell.
#[derive(Debug, Clone, PartialEq)]
pub struct TextRun {
    pub block: usize,
    /// Where the run starts in the block's text.
    pub base: usize,
    pub paragraph: Paragraph,
    pub lines: Vec<Line>,
}

impl TextRun {
    /// The place in the chapter of byte `at` of the run's paragraph.
    pub fn position(&self, at: usize) -> Position {
        Position {
            block: self.block,
            byte: self.base + self.paragraph.block_offset(at),
        }
    }

    /// The byte of the run's paragraph showing byte `at` of the block's text.
    pub fn offset(&self, at: usize) -> usize {
        at.saturating_sub(self.base) + self.paragraph.prefix
    }
}

/// A paginated chapter.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub settings: Settings,
    pub runs: Vec<TextRun>,
    pub pages: Vec<Page>,
}

impl Layout {
    /// The page showing `pos` (N3: positions, not page numbers, are what we store).
    pub fn page_of(&self, pos: Position) -> usize {
        self.pages
            .partition_point(|p| p.start <= pos)
            .saturating_sub(1)
    }

    /// The run and lines a text item shows.
    pub fn lines(&self, item: &Item) -> Option<(&TextRun, &[Line])> {
        let ItemKind::Text { run, first, last } = item.kind else {
            return None;
        };
        let run = self.runs.get(run)?;
        Some((run, run.lines.get(first..last)?))
    }

    /// What to draw for a text item, and the run it comes from.
    pub fn fragment(&self, item: &Item) -> Option<(&TextRun, Fragment)> {
        let (run, lines) = self.lines(item)?;
        Some((run, run.paragraph.fragment(lines)))
    }

    /// The first position drawn at or below `y` points down page `page` (continuous scroll).
    pub fn position_at(&self, page: usize, y: f32) -> Position {
        let Some(page) = self.pages.get(page) else {
            return Position::default();
        };
        let Some(item) = page
            .items
            .iter()
            .find(|i| i.y + i.height > y)
            .or(page.items.last())
        else {
            return page.start;
        };
        let Some((run, lines)) = self.lines(item) else {
            return start_of(item.block);
        };
        let top = lines.first().map_or(0.0, |l| l.top);
        lines
            .iter()
            .find(|l| item.y + l.bottom - top > y + 0.5)
            .or(lines.last())
            .map_or(start_of(item.block), |l| run.position(l.range.start))
    }

    /// How far down its page `pos` is drawn, in points from the top of the column.
    pub fn y_of(&self, pos: Position) -> Option<f32> {
        let page = self.pages.get(self.page_of(pos))?;
        let item = page
            .items
            .iter()
            .rfind(|i| match self.lines(i) {
                Some((run, lines)) => lines
                    .first()
                    .is_some_and(|l| run.position(l.range.start) <= pos),
                None => i.block <= pos.block,
            })
            .or(page.items.first())?;
        let within = self.lines(item).and_then(|(run, lines)| {
            let line = lines.iter().rfind(|l| run.position(l.range.start) <= pos)?;
            Some(line.top - lines.first()?.top)
        });
        Some(item.y + within.unwrap_or(0.0))
    }
}

/// Paginates `chapter`. `image_size` gives an image's pixel size by its path in the book.
pub fn paginate(
    chapter: &Chapter,
    settings: &Settings,
    measure: &mut dyn Measure,
    image_size: &dyn Fn(&str) -> Option<(f32, f32)>,
) -> Layout {
    let is_heading = |i: usize| {
        chapter
            .blocks
            .get(i)
            .is_some_and(|b| matches!(b.style.role, BlockRole::Heading(_)))
    };
    let mut p = Paginator {
        settings,
        width: settings.column_width(),
        measure,
        image_size,
        runs: Vec::new(),
        f: Filler::new(settings.column_height(), &is_heading),
    };
    for (index, block) in chapter.blocks.iter().enumerate() {
        if block.style.break_before && !p.f.is_empty() {
            p.f.break_page();
        }
        match &block.content {
            BlockContent::Text { .. } => {
                let prev = index.checked_sub(1).and_then(|i| chapter.blocks.get(i));
                p.text(index, block, prev);
            }
            BlockContent::Image {
                path,
                alt,
                width,
                float,
            } => {
                let kind = ItemKind::Image {
                    path: path.clone(),
                    alt: alt.clone(),
                };
                let drawn = p.picture_size(path, *width, float.is_some());
                match float {
                    Some(side) => p.floated(index, kind, drawn, *side),
                    None => p.centred(index, block, kind, drawn),
                }
            }
            BlockContent::Rule => {
                let size = (p.width * 0.4, settings.font_size);
                p.centred(index, block, ItemKind::Rule, size);
            }
        }
    }
    Layout {
        settings: *settings,
        runs: p.runs,
        pages: p.f.into_pages(),
    }
}

pub(crate) struct Paginator<'a> {
    pub settings: &'a Settings,
    pub width: f32,
    pub measure: &'a mut dyn Measure,
    image_size: &'a dyn Fn(&str) -> Option<(f32, f32)>,
    pub runs: Vec<TextRun>,
    pub f: Filler<'a>,
}

impl Paginator<'_> {
    /// Breaks a paragraph into lines and keeps it, returning its index in the layout.
    pub fn add_run(&mut self, block: usize, base: usize, p: Paragraph, width: f32) -> usize {
        let lines = break_lines(&p, width, self.settings.language, self.measure);
        self.runs.push(TextRun {
            block,
            base,
            paragraph: p,
            lines,
        });
        self.runs.len() - 1
    }

    fn text(&mut self, index: usize, block: &Block, prev: Option<&Block>) {
        let Some((para, spacing)) = prepare(block, prev, self.settings) else {
            return;
        };
        self.f.gap = self.f.gap.max(spacing.top);
        if let Some(row) = &block.row {
            self.f.clear();
            self.row(index, &para, row);
            self.f.gap = spacing.bottom.max(self.settings.font_size * 0.35);
            return;
        }
        let keep = block.style.keep_together;
        let left = self.beside_picture(index, para, keep);
        if let Some((base, para)) = left {
            let inner = (self.width - para.inset_left - para.inset_right).max(self.width * 0.5);
            let x = para.inset_left;
            if para.hang > 0.0 && base == 0 {
                self.hanging(index, para, inner, keep);
            } else {
                let run = self.add_run(index, base, para, inner);
                self.place_lines(run, x, inner, keep);
            }
        }
        self.f.gap = spacing.bottom;
    }

    /// Sets as much of `para` as fits next to a floated picture. Returns what is left to set
    /// below it, and where that starts in the block.
    fn beside_picture(
        &mut self,
        index: usize,
        para: Paragraph,
        keep: bool,
    ) -> Option<(usize, Paragraph)> {
        let Some(beside) = self.f.beside else {
            return Some((0, para));
        };
        let top = self.f.next_top();
        let height = beside.until - top;
        let inner = self.width - beside.taken - para.inset_left;
        if height < para.line_height * 0.6 || inner < para.size * BESIDE_LEAST {
            self.f.clear();
            return Some((0, para));
        }
        let lines = break_lines(&para, inner, self.settings.language, self.measure);
        let first = lines.first().map_or(0.0, |l| l.top);
        // A line that starts beside the picture stays narrow to its end.
        let narrow = lines
            .iter()
            .take_while(|l| l.top - first < height - 1.0)
            .count();
        let x = para.inset_left
            + if beside.side == Side::Left {
                beside.taken
            } else {
                0.0
            };
        let rest = self.first_lines(index, para, lines, narrow);
        self.place_lines(self.runs.len() - 1, x, inner, keep);
        if rest.is_some() {
            self.f.clear();
        }
        rest
    }

    /// Keeps the first `count` of a paragraph's `lines` as a run. Returns what is left of the
    /// paragraph, and where that starts in the block.
    fn first_lines(
        &mut self,
        block: usize,
        mut para: Paragraph,
        mut lines: Vec<Line>,
        count: usize,
    ) -> Option<(usize, Paragraph)> {
        let rest = lines.get(count).map(|l| {
            let at = l.range.start;
            (para.block_offset(at), para.tail(at))
        });
        lines.truncate(count);
        if let (Some(_), Some(last)) = (&rest, lines.last()) {
            para.text.truncate(last.range.end);
            let end = para.text.len();
            para.spans.retain_mut(|s| {
                s.range.end = s.range.end.min(end);
                s.range.start < s.range.end
            });
        }
        self.runs.push(TextRun {
            block,
            base: 0,
            paragraph: para,
            lines,
        });
        rest
    }

    /// A paragraph whose first line starts to the left of the others, as in verse and
    /// bibliographies.
    fn hanging(&mut self, index: usize, para: Paragraph, inner: f32, keep: bool) {
        let (x, hang) = (para.inset_left, para.hang);
        let wide = inner + hang;
        let lines = break_lines(&para, wide, self.settings.language, self.measure);
        // The first line never stands alone at the foot of a page.
        self.f
            .make_room(para.line_height * if lines.len() > 1 { 2.0 } else { 1.0 });
        let rest = self.first_lines(index, para, lines, 1);
        self.place_lines(self.runs.len() - 1, x - hang, wide, keep);
        if let Some((base, rest)) = rest {
            let run = self.add_run(index, base, rest, inner);
            self.place_lines(run, x, inner, keep);
        }
    }

    /// Splits a run's lines over pages. `keep` holds them on one page when they fit on one.
    pub fn place_lines(&mut self, run: usize, x: f32, width: f32, keep: bool) {
        let Some(text) = self.runs.get(run) else {
            return;
        };
        // Tops and bottoms are all that is needed, and the runs can't stay borrowed.
        let rows: Vec<(f32, f32)> = text.lines.iter().map(|l| (l.top, l.bottom)).collect();
        let starts: Vec<Position> = text
            .lines
            .iter()
            .map(|l| text.position(l.range.start))
            .collect();
        let block = text.block;
        let height = |first: usize, last: usize| rows[last - 1].1 - rows[first].0;
        if keep && !rows.is_empty() && height(0, rows.len()) <= self.f.height {
            self.f.make_room(height(0, rows.len()));
        }
        let mut first = 0;
        while first < rows.len() {
            let room = self.f.room();
            let fits = rows[first..]
                .iter()
                .take_while(|r| r.1 - rows[first].0 <= room + 0.01)
                .count();
            let remaining = rows.len() - first;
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
                if n == 0 && self.f.is_empty() {
                    n = fits.max(1);
                }
            }
            if n > 0 {
                let last = first + n;
                let item = Item {
                    block,
                    kind: ItemKind::Text { run, first, last },
                    y: 0.0,
                    height: height(first, last),
                    x,
                    width,
                };
                self.f.place(starts[first], vec![item]);
                first = last;
            }
            if first < rows.len() {
                self.f.break_page();
            }
        }
    }

    /// A picture's drawn size: what the book asks for, or its own, shrunk to fit.
    fn picture_size(&self, path: &str, asked: ImageWidth, floats: bool) -> (f32, f32) {
        let (w, h) = (self.image_size)(path).unwrap_or((self.width, self.width * 0.6));
        let (w, h) = (w.max(1.0), h.max(1.0));
        let wanted = match asked {
            ImageWidth::Natural => w,
            ImageWidth::Em(em) => em * self.settings.font_size,
            ImageWidth::Share(share) => share * self.width,
        };
        let most = if floats {
            self.width * FLOAT_MOST
        } else {
            self.width
        };
        let tallest = self.settings.screen_height();
        let scale = (wanted.clamp(1.0, most) / w).min(tallest / h);
        (w * scale, h * scale)
    }

    fn centred(&mut self, index: usize, block: &Block, kind: ItemKind, (w, h): (f32, f32)) {
        let em = self.settings.font_size;
        self.f.clear();
        self.f.gap = self.f.gap.max(block.style.margin_top_em * em);
        self.f.make_room(h);
        let item = Item {
            block: index,
            kind,
            y: 0.0,
            height: h,
            x: (self.width - w) / 2.0,
            width: w,
        };
        self.f.place(start_of(index), vec![item]);
        self.f.gap = block.style.margin_bottom_em * em;
    }

    fn floated(&mut self, index: usize, kind: ItemKind, (w, h): (f32, f32), side: Side) {
        self.f.clear();
        self.f.make_room(h);
        let item = Item {
            block: index,
            kind,
            y: 0.0,
            height: h,
            x: match side {
                Side::Left => 0.0,
                Side::Right => self.width - w,
            },
            width: w,
        };
        let until = self.f.next_top() + h;
        self.f.float(start_of(index), vec![item]);
        self.f.beside = Some(Beside {
            side,
            until,
            taken: w + self.settings.font_size * GUTTER,
        });
    }
}

pub(crate) fn start_of(block: usize) -> Position {
    Position { block, byte: 0 }
}
