//! Table rows: cells side by side on one shared grid, or stacked when the columns would be too
//! narrow to read (DoD L1, L2).

use folio_doc::{Cell, Column, Position, Row};

use crate::paginate::{Item, ItemKind, Paginator};
use crate::paragraph::Paragraph;

/// Space between columns, in em.
const GAP: f32 = 0.7;
/// The width of a character in em, on the wide side: headings are bold.
const CHAR: f32 = 0.56;

/// Each column's width: room for its longest word, and a share of what's left by how much more
/// its cells hold. None when the words alone don't fit.
fn widths(columns: &[Column], room: f32, em: f32) -> Option<Vec<f32>> {
    let points = |chars: usize| f32::from(u16::try_from(chars).unwrap_or(u16::MAX)) * CHAR * em;
    let least = |c: &Column| points(c.word) + em * GAP;
    let more = |c: &Column| points(c.cell.saturating_sub(c.word) + 1);
    let spare = room - columns.iter().map(least).sum::<f32>();
    let stretch = spare / columns.iter().map(more).sum::<f32>().max(1.0);
    (spare >= 0.0).then(|| {
        columns
            .iter()
            .map(|c| least(c) + more(c) * stretch)
            .collect()
    })
}

impl Paginator<'_> {
    pub(crate) fn row(&mut self, index: usize, para: &Paragraph, row: &Row) {
        let gap = para.size * GAP;
        let room = self.width - para.inset_left - para.inset_right;
        let Some(columns) = widths(&row.columns, room, para.size) else {
            self.stacked(index, para, row, room);
            return;
        };
        let width = |c: &Cell| columns.iter().skip(c.column).take(c.span).sum::<f32>() - gap;
        let left = |c: &Cell| para.inset_left + columns.iter().take(c.column).sum::<f32>();
        let from = self.runs.len();
        let mut items = Vec::with_capacity(row.cells.len());
        for cell in &row.cells {
            let run = self.add_run(
                index,
                cell.range.start,
                para.cut(&cell.range, cell.align),
                width(cell),
            );
            let lines = &self.runs[run].lines;
            let (Some(first), Some(last)) = (lines.first(), lines.last()) else {
                continue;
            };
            items.push(Item {
                block: index,
                kind: ItemKind::Text {
                    run,
                    first: 0,
                    last: lines.len(),
                },
                y: 0.0,
                height: last.bottom - first.top,
                x: left(cell),
                width: width(cell),
            });
        }
        let height = items.iter().map(|i| i.height).fold(0.0, f32::max);
        if height > self.f.height {
            // Taller than a page: only stacked text can run over the break.
            self.runs.truncate(from);
            self.stacked(index, para, row, room);
            return;
        }
        if !items.is_empty() {
            self.f.make_room(height);
            let start = Position {
                block: index,
                byte: 0,
            };
            self.f.place(start, items);
        }
    }

    /// Each cell under the one before, those after the first indented.
    fn stacked(&mut self, index: usize, para: &Paragraph, row: &Row, room: f32) {
        for (i, cell) in row.cells.iter().filter(|c| !c.range.is_empty()).enumerate() {
            let inset = if i == 0 { 0.0 } else { para.size };
            let cut = para.cut(&cell.range, folio_doc::TextAlign::Start);
            let run = self.add_run(index, cell.range.start, cut, room - inset);
            self.place_lines(run, para.inset_left + inset, room - inset, false);
        }
    }
}
