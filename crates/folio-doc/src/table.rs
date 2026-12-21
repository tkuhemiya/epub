//! Tables: each row becomes one block whose text holds its cells, with the grid beside it
//! (DoD L1, L2). Every row of a table shares the same column widths.

use roxmltree::Node;

use crate::build::{BlockCtx, Builder, LocalName, block_style, finish};
use crate::model::{BlockRole, Cell, Column, Position, Row, TextAlign};
use crate::style::{Computed, Display};

/// Between cells in a row's text, so search and copying don't run words together.
const GAP: &str = "\t";
/// A column is weighed by its longest cell, up to this many characters: beyond it, it wraps.
const WIDE: usize = 40;

/// A row's node with its computed style.
type StyledRow<'a, 'i> = (Node<'a, 'i>, Computed);

impl Builder<'_> {
    /// Lays out `table` as rows. False when it has a single column: such tables only place
    /// ordinary content, which flows as usual.
    pub fn walk_table(&mut self, table: Node<'_, '_>, c: &Computed, ctx: BlockCtx) -> bool {
        let mut rows: Vec<StyledRow<'_, '_>> = Vec::new();
        self.collect_rows(table, c, &mut rows);
        let grid = place_cells(&rows);
        let columns = grid
            .iter()
            .flatten()
            .map(|(_, column, span)| column + span)
            .max()
            .unwrap_or(0);
        if columns < 2 {
            return false;
        }
        self.flush(0.0);
        for child in table.children().filter(|n| n.has_tag_name_local("caption")) {
            let caption = self.styler.compute(child, c);
            let mut inner = ctx;
            inner.style = block_style(&caption, BlockRole::Styled);
            self.walk_children(child, &caption, inner);
            self.flush(0.3);
        }
        let first = self.blocks.len();
        let mut columns = vec![Column::default(); columns];
        for ((row, style), cells) in rows.iter().zip(&grid) {
            self.walk_row(*row, style, ctx, cells, &mut columns);
        }
        let space = c.space();
        for block in self.blocks.iter_mut().skip(first) {
            if let Some(row) = &mut block.row {
                row.columns.clone_from(&columns);
            }
        }
        if let Some(block) = self.blocks.get_mut(first) {
            block.style.margin_top_em = space[0];
        }
        if let Some(block) = self.blocks.last_mut() {
            block.style.margin_bottom_em = space[2];
        }
        true
    }

    fn collect_rows<'a, 'i>(
        &self,
        node: Node<'a, 'i>,
        c: &Computed,
        rows: &mut Vec<StyledRow<'a, 'i>>,
    ) {
        for child in node.children().filter(Node::is_element) {
            let style = self.styler.compute(child, c);
            if style.display == Display::None {
                continue;
            }
            match child.tag_name().name().to_ascii_lowercase().as_str() {
                "tr" => rows.push((child, style)),
                "thead" | "tbody" | "tfoot" => self.collect_rows(child, &style, rows),
                _ => {}
            }
        }
    }

    fn walk_row(
        &mut self,
        row: Node<'_, '_>,
        c: &Computed,
        ctx: BlockCtx,
        cells: &[(Node<'_, '_>, usize, usize)],
        columns: &mut [Column],
    ) {
        let mut inner = ctx;
        inner.style = block_style(c, BlockRole::Styled);
        inner.style.margin_left_em = ctx.style.margin_left_em;
        inner.style.margin_right_em = ctx.style.margin_right_em;
        self.ensure_para(inner);
        let block = self.blocks.len();
        if let Some(id) = row.attribute("id") {
            let pos = Position { block, byte: 0 };
            self.anchors.entry(id.to_owned()).or_insert(pos);
        }
        let mut placed = Vec::with_capacity(cells.len());
        for (i, &(node, column, span)) in cells.iter().enumerate() {
            let style = self.styler.compute(node, c);
            if i > 0 {
                self.push_raw(GAP, &c.text, None);
            }
            let start = self.text_len();
            if let Some(id) = node.attribute("id") {
                let pos = Position { block, byte: start };
                self.anchors.entry(id.to_owned()).or_insert(pos);
            }
            self.cell = Some(start);
            self.walk_children(node, &style, inner);
            self.cell = None;
            let text = self.para.as_ref().and_then(|p| p.text.get(start..));
            let kept = text.unwrap_or_default().trim_end().len();
            if let Some(p) = &mut self.para {
                p.text.truncate(start + kept);
                for s in &mut p.spans {
                    s.range.end = s.range.end.min(start + kept);
                }
                p.spans.retain(|s| s.range.start < s.range.end);
            }
            let text = self.para.as_ref().and_then(|p| p.text.get(start..));
            let chars = |s: &str| s.chars().count();
            let text = text.unwrap_or_default();
            if span == 1
                && let Some(c) = columns.get_mut(column)
            {
                let widest = text.lines().map(chars).max().unwrap_or(0).min(WIDE);
                c.cell = c.cell.max(widest);
                let word = text.split_whitespace().map(chars).max().unwrap_or(0);
                c.word = c.word.max(word);
            }
            placed.push(Cell {
                range: start..start + kept,
                column,
                span,
                align: style.align.unwrap_or(TextAlign::Start),
            });
        }
        if let Some(p) = self.para.take() {
            let grid = Row {
                cells: placed,
                columns: Vec::new(),
            };
            self.blocks.extend(finish(p, Some(grid), 0.0));
        }
        self.blocks.append(&mut self.held);
    }

    fn text_len(&self) -> usize {
        self.para.as_ref().map_or(0, |p| p.text.len())
    }
}

/// Each row's cells as `(node, column, columns spanned)`, stepping over cells that reach down
/// from rows above.
fn place_cells<'a, 'i>(rows: &[StyledRow<'a, 'i>]) -> Vec<Vec<(Node<'a, 'i>, usize, usize)>> {
    // How many more rows each column is taken for.
    let mut taken: Vec<usize> = Vec::new();
    rows.iter()
        .map(|(row, _)| {
            let mut column = 0;
            let mut held: Vec<usize> = taken.clone();
            let mut out = Vec::new();
            for cell in row
                .children()
                .filter(|n| n.has_tag_name_local("td") || n.has_tag_name_local("th"))
            {
                while held.get(column).is_some_and(|&n| n > 0) {
                    column += 1;
                }
                let count = |name| {
                    cell.attribute(name)
                        .and_then(|v: &str| v.trim().parse::<usize>().ok())
                        .unwrap_or(1)
                        .clamp(1, 100)
                };
                let (span, down) = (count("colspan"), count("rowspan"));
                if held.len() < column + span {
                    held.resize(column + span, 0);
                }
                for h in &mut held[column..column + span] {
                    *h = down;
                }
                out.push((cell, column, span));
                column += span;
            }
            taken = held.into_iter().map(|n| n.saturating_sub(1)).collect();
            out
        })
        .collect()
}
