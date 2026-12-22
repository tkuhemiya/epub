//! Filling pages from top to bottom: gaps between blocks, page breaks that carry a heading along
//! with its text, and pictures text runs beside.

use folio_doc::{Position, Side};

use crate::paginate::{Item, Page};

/// A floated picture, while there is still room beside it.
#[derive(Debug, Clone, Copy)]
pub struct Beside {
    pub side: Side,
    /// Where the picture ends, down the page.
    pub until: f32,
    /// The width it takes from the column, gutter included.
    pub taken: f32,
}

pub struct Filler<'a> {
    pub height: f32,
    pub pages: Vec<Page>,
    current: Page,
    /// Where each item on the current page starts, so a carried heading can start its page.
    starts: Vec<Position>,
    y: f32,
    pub gap: f32,
    pub beside: Option<Beside>,
    is_heading: &'a dyn Fn(usize) -> bool,
}

impl<'a> Filler<'a> {
    pub fn new(height: f32, is_heading: &'a dyn Fn(usize) -> bool) -> Self {
        Self {
            height,
            pages: Vec::new(),
            current: Page::default(),
            starts: Vec::new(),
            y: 0.0,
            gap: 0.0,
            beside: None,
            is_heading,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.current.items.is_empty()
    }

    /// Height left under the next gap.
    pub fn room(&self) -> f32 {
        self.height - self.next_top()
    }

    /// Where the next item's top goes.
    pub fn next_top(&self) -> f32 {
        self.y + if self.is_empty() { 0.0 } else { self.gap }
    }

    /// Starts a new page if `height` doesn't fit on this one and something is on it already.
    pub fn make_room(&mut self, height: f32) {
        if height > self.room() + 0.01 && !self.is_empty() {
            self.break_page();
        }
    }

    /// Moves below a floated picture.
    pub fn clear(&mut self) {
        if let Some(beside) = self.beside.take()
            && beside.until > self.y
        {
            self.y = beside.until;
        }
    }

    /// Starts a new page, carrying a trailing heading along so it stays with its text.
    pub fn break_page(&mut self) {
        self.beside = None;
        let mut carried = Vec::new();
        while self.current.items.len() > 1
            && self
                .current
                .items
                .last()
                .is_some_and(|i| (self.is_heading)(i.block))
        {
            carried.extend(self.current.items.pop().zip(self.starts.pop()));
        }
        self.finish_page();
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

    fn finish_page(&mut self) {
        self.starts.clear();
        let done = std::mem::take(&mut self.current);
        if !done.items.is_empty() {
            self.pages.push(done);
        }
    }

    /// Places `items` side by side and moves below the tallest. Their `y`s are offsets from the
    /// shared top.
    pub fn place(&mut self, start: Position, items: Vec<Item>) {
        let bottom = items.iter().map(|i| i.y + i.height).fold(0.0, f32::max);
        self.float(start, items);
        self.y += bottom;
        self.gap = 0.0;
    }

    /// Places `items` without moving down past them, so the next text can sit beside them.
    pub fn float(&mut self, start: Position, items: Vec<Item>) {
        let top = self.next_top();
        if self.is_empty() {
            self.current.start = start;
        }
        self.y = top;
        self.gap = 0.0;
        for mut item in items {
            item.y += top;
            self.current.items.push(item);
            self.starts.push(start);
        }
    }

    pub fn into_pages(mut self) -> Vec<Page> {
        self.finish_page();
        if self.pages.is_empty() {
            self.pages.push(Page::default());
        }
        self.pages
    }
}
