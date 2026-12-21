//! Places in a book: progress and time left (DoD N5, P5), the contents, where links lead, and
//! where highlights sit (H2).

use std::rc::Rc;

use folio_doc::{Block, Chapter, Position, chapter_of_cfi};

use crate::Book;
use crate::book::{Heading, Spot};

fn words(text: &str) -> usize {
    text.split_whitespace().count()
}

/// Words between two positions of a chapter; None is its end.
pub fn words_between(chapter: &Chapter, from: Position, to: Option<Position>) -> usize {
    let last = to.map_or(chapter.blocks.len(), |t| t.block + 1);
    chapter
        .blocks
        .iter()
        .enumerate()
        .take(last)
        .skip(from.block)
        .filter_map(|(i, block)| {
            let text = block.text()?;
            let start = if i == from.block { from.byte } else { 0 };
            let end = match to {
                Some(t) if t.block == i => t.byte,
                _ => text.len(),
            };
            text.get(start..end).map(words)
        })
        .sum()
}

impl Book {
    /// Words on the page being shown, for the reading log (DoD R1).
    pub fn words_on_page(&self) -> u32 {
        let Some(settings) = self.last_settings() else {
            return 0;
        };
        let (Some(layout), Some(chapter)) = (
            self.layout(self.at.chapter, &settings),
            self.chapter(self.at.chapter),
        ) else {
            return 0;
        };
        let page = layout.page_of(self.at.pos);
        let Some(start) = layout.pages.get(page).map(|p| p.start) else {
            return 0;
        };
        let end = layout.pages.get(page + 1).map(|p| p.start);
        u32::try_from(words_between(&chapter, start, end)).unwrap_or(u32::MAX)
    }

    /// Words left in this chapter and in the whole book (P5). Chapters not parsed yet are
    /// estimated from their size, so asking never parses the book.
    pub fn words_left(&self) -> (f32, f32) {
        let here = self
            .chapter(self.at.chapter)
            .map_or(0, |c| words_between(&c, self.at.pos, None));
        let after: usize = self.weights.iter().skip(self.at.chapter + 1).sum();
        let here = here as f32;
        (here, here + after as f32 * self.words_per_weight())
    }

    fn words_per_weight(&self) -> f32 {
        if let Some(density) = self.density.get() {
            return density;
        }
        let loaded = self.loaded.borrow();
        let (mut count, mut weight) = (0, 0);
        for (i, chapter) in loaded.iter() {
            count += words_between(chapter, Position::default(), None);
            weight += self.weights.get(*i).copied().unwrap_or(0);
        }
        // An English word is about six characters; markup adds some.
        let density = if count > 500 && weight > 0 {
            count as f32 / weight as f32
        } else {
            0.15
        };
        self.density.set(Some(density));
        density
    }

    /// Fraction of the book before `at` (N5). Uses characters for eager books and uncompressed
    /// spine byte weights for lazy books so progress never forces parsing the whole book.
    pub fn progress(&self) -> f32 {
        self.progress_at(self.at)
    }

    pub fn progress_at(&self, at: Spot) -> f32 {
        if self.total_weight == 0 {
            return 0.0;
        }
        let Some(&before) = self.weights_before.get(at.chapter) else {
            return 1.0;
        };
        let weight = self.weights.get(at.chapter).copied().unwrap_or(0);
        let within = self.loaded.borrow().get(&at.chapter).map_or(0, |ch| {
            let chars = |b: &Block| b.text().map_or(0, |t| t.chars().count());
            let total = ch.char_count();
            let done: usize = ch.blocks.iter().take(at.pos.block).map(chars).sum();
            weight.saturating_mul(done) / total.max(1)
        });
        ratio(before + within, self.total_weight)
    }

    /// Rounded reading progress (`0..=100`) without lossy float casts.
    #[must_use]
    pub fn progress_percent(&self) -> u8 {
        let last = self.at.chapter + 1 == self.chapter_count();
        if last && self.turned(crate::Turn::Forward).is_none() && self.last_settings().is_some() {
            return 100;
        }
        let clamped = (self.progress().clamp(0.0, 1.0) * 100.0).round();
        (0u8..=100)
            .find(|&p| f32::from(p) >= clamped)
            .unwrap_or(100)
    }

    /// The place a fraction of the way through (the scrubber).
    pub fn spot_at(&self, fraction: f32) -> Spot {
        let goal = fraction.clamp(0.0, 1.0) * self.total_weight as f32;
        let chapter = self
            .weights_before
            .partition_point(|&w| w as f32 <= goal)
            .saturating_sub(1);
        let start = self.weights_before.get(chapter).copied().unwrap_or(0) as f32;
        let weight = self.weights.get(chapter).copied().unwrap_or(0) as f32;
        let share = if weight > 0.0 {
            (goal - start) / weight
        } else {
            0.0
        };
        let pos = self.chapter(chapter).map_or(Position::default(), |c| {
            let chars = |b: &Block| b.text().map_or(0, |t| t.chars().count()) as f32;
            let mut left = share * c.char_count() as f32;
            let block = c.blocks.iter().position(|b| {
                left -= chars(b);
                left < 0.0
            });
            Position {
                block: block.unwrap_or(c.blocks.len().saturating_sub(1)),
                byte: 0,
            }
        });
        Spot { chapter, pos }
    }

    /// Where chapters start, as fractions of the book, for the scrubber's marks (N5).
    pub fn chapter_marks(&self) -> Vec<f32> {
        let mut chapters: Vec<usize> = self
            .about
            .contents
            .iter()
            .filter(|h| h.depth == 0)
            .map(|h| h.chapter)
            .collect();
        chapters.sort_unstable();
        chapters.dedup();
        chapters
            .into_iter()
            .filter_map(|c| self.weights_before.get(c))
            .map(|&before| ratio(before, self.total_weight))
            .filter(|&f| f > 0.0)
            .collect()
    }

    /// The contents entry `at` is under.
    pub fn heading_at(&self, at: Spot) -> Option<usize> {
        let contents = &self.about.contents;
        let chapter = self.loaded.borrow().get(&at.chapter).cloned();
        let reached = |h: &Heading| {
            h.chapter < at.chapter
                || h.chapter == at.chapter
                    && h.fragment.as_ref().is_none_or(|id| {
                        chapter
                            .as_ref()
                            .and_then(|c| c.anchors.get(id))
                            .is_none_or(|p| *p <= at.pos)
                    })
        };
        contents.iter().rposition(reached)
    }

    /// What the chapter being read is called.
    pub fn chapter_title(&self, at: Spot) -> String {
        self.heading_at(at)
            .and_then(|i| self.about.contents.get(i))
            .map(|h| h.title.clone())
            .or_else(|| {
                let title = self.chapter(at.chapter)?.title.clone()?;
                (!title.is_empty() && title != self.title).then_some(title)
            })
            .unwrap_or_else(|| format!("Chapter {} of {}", at.chapter + 1, self.chapter_count()))
    }

    /// The place a contents entry points at.
    pub fn spot_of(&self, heading: &Heading) -> Spot {
        let pos = heading.fragment.as_ref().and_then(|id| {
            let chapter = self.chapter(heading.chapter)?;
            chapter.anchors.get(id).copied()
        });
        Spot {
            chapter: heading.chapter,
            pos: pos.unwrap_or_default(),
        }
    }

    /// The chapter and element a link inside the book leads to.
    pub fn link_target(&self, link: &str) -> Option<(usize, Rc<Chapter>, Option<String>)> {
        let (path, id) = match link.split_once('#') {
            Some((path, id)) => (path, Some(id.to_owned())),
            None => (link, None),
        };
        let index = if path.is_empty() {
            self.at.chapter
        } else {
            self.about
                .paths
                .iter()
                .position(|p| p == path)
                // Books made without paths have one chapter's links to go by: its own.
                .or_else(|| self.about.paths.is_empty().then_some(self.at.chapter))?
        };
        Some((index, self.chapter(index)?, id))
    }

    /// The highlights in a chapter, as `(index, start, end)`, by where their CFIs land in this
    /// layout-free text (H2).
    pub fn highlights_in(&self, chapter: usize) -> Vec<(usize, Position, Position)> {
        let Some(content) = self.chapter(chapter) else {
            return Vec::new();
        };
        self.about
            .highlights
            .iter()
            .enumerate()
            .filter(|(_, h)| chapter_of_cfi(&h.start) == Some(chapter))
            .filter_map(|(i, h)| {
                let start = content.position_of_cfi(&h.start)?;
                let end = content.position_of_cfi(&h.end)?;
                (start < end).then_some((i, start, end))
            })
            .collect()
    }

    /// The text from `start` to `end`, blocks on lines of their own.
    pub fn text_between(&self, chapter: usize, start: Position, end: Position) -> String {
        let Some(content) = self.chapter(chapter) else {
            return String::new();
        };
        let mut parts = Vec::new();
        for (i, block) in content
            .blocks
            .iter()
            .enumerate()
            .take(end.block + 1)
            .skip(start.block)
        {
            let Some(text) = block.text() else { continue };
            let from = if i == start.block { start.byte } else { 0 };
            let to = if i == end.block { end.byte } else { text.len() };
            parts.extend(text.get(from..to).filter(|t| !t.is_empty()));
        }
        parts.join("\n")
    }
}

/// `part / whole` to a ten-thousandth, which is plenty for a progress bar.
fn ratio(part: usize, whole: usize) -> f32 {
    let parts = part.min(whole).saturating_mul(10_000) / whole.max(1);
    f32::from(u16::try_from(parts).unwrap_or(10_000)) / 10_000.0
}
