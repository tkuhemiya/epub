//! An open book and where the reader is in it, with page turning (DoD N1, N3, N4).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use folio_doc::{Chapter, Position};
use folio_layout::{Layout, Settings, paginate};

use crate::measure::RuneMeasure;

/// A place in the book: a chapter (spine item) and a position in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Spot {
    pub chapter: usize,
    pub pos: Position,
}

/// The loader inside [`Resources`].
pub type LoadResource = dyn Fn(&str) -> Option<Vec<u8>>;

/// Reads a resource (an image) from the book by its path. The app supplies it, so the UI never
/// touches files itself.
#[derive(Clone)]
pub struct Resources(pub Rc<LoadResource>);

impl std::fmt::Debug for Resources {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Resources")
    }
}

/// Lazily loads one chapter and its image sizes when first needed (DoD Q3).
pub type LoadChapter = dyn Fn(usize) -> Option<(Chapter, HashMap<String, (f32, f32)>)>;

#[derive(Clone)]
pub struct ChapterLoader(pub Rc<LoadChapter>);

impl std::fmt::Debug for ChapterLoader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ChapterLoader")
    }
}

/// A book, parsed (eagerly or lazily per chapter) and ready to lay out.
#[derive(Debug)]
pub struct Book {
    /// Content hash, the book's identity in the library (DoD L7b).
    pub id: String,
    pub title: String,
    /// Eagerly parsed chapters (empty when `chapter_loader` is set).
    pub chapters: Vec<Chapter>,
    /// Pixel sizes of images by their path in the book.
    pub images: HashMap<String, (f32, f32)>,
    /// Where the reader is. Changes only when the reader turns or jumps, never on relayout, so a
    /// rotate-and-back lands on the same page (N3).
    pub at: Spot,
    /// Total spine items (matches `chapters.len()` for eager books).
    chapter_count: usize,
    /// Cumulative weight (chars for eager, uncompressed bytes for lazy) before each chapter.
    weights_before: Vec<usize>,
    /// Per-chapter weight (only used for lazy intra-chapter progress interpolation).
    chapter_weights: Vec<usize>,
    total_weight: usize,
    layouts: RefCell<Layouts>,
    /// Optional lazy chapter loader and cache.
    chapter_loader: Option<ChapterLoader>,
    loaded_chapters: RefCell<HashMap<usize, Rc<Chapter>>>,
    lazy_images: RefCell<HashMap<String, (f32, f32)>>,
    /// Where image bytes come from, when the app provides them.
    pub resources: Option<Resources>,
    decoded: RefCell<HashMap<String, rune::image::Image>>,
}

#[derive(Debug, Default)]
struct Layouts {
    settings: Option<Settings>,
    chapters: HashMap<usize, Rc<Layout>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    Forward,
    Back,
}

impl Book {
    pub fn new(
        id: String,
        title: String,
        chapters: Vec<Chapter>,
        images: HashMap<String, (f32, f32)>,
    ) -> Self {
        let count = chapters.len();
        let mut weights_before = Vec::with_capacity(count);
        let mut chapter_weights = Vec::with_capacity(count);
        let mut total = 0;
        for c in &chapters {
            weights_before.push(total);
            let w = c.char_count();
            chapter_weights.push(w);
            total += w;
        }
        Self {
            id,
            title,
            chapters,
            images,
            at: Spot::default(),
            chapter_count: count,
            weights_before,
            chapter_weights,
            total_weight: total,
            layouts: RefCell::default(),
            chapter_loader: None,
            loaded_chapters: RefCell::default(),
            lazy_images: RefCell::default(),
            resources: None,
            decoded: RefCell::default(),
        }
    }

    /// Creates a lazily-loaded book where chapters parse on demand instead of blocking open (Q3).
    #[must_use]
    pub fn new_lazy(
        id: String,
        title: String,
        chapter_sizes: Vec<usize>,
        loader: ChapterLoader,
    ) -> Self {
        let count = chapter_sizes.len();
        let mut weights_before = Vec::with_capacity(count);
        let mut total = 0;
        for &sz in &chapter_sizes {
            weights_before.push(total);
            total += sz;
        }
        Self {
            id,
            title,
            chapters: Vec::new(),
            images: HashMap::new(),
            at: Spot::default(),
            chapter_count: count,
            weights_before,
            chapter_weights: chapter_sizes,
            total_weight: total,
            layouts: RefCell::default(),
            chapter_loader: Some(loader),
            loaded_chapters: RefCell::default(),
            lazy_images: RefCell::default(),
            resources: None,
            decoded: RefCell::default(),
        }
    }

    /// Number of chapters (spine items) in the book.
    #[must_use]
    pub fn chapter_count(&self) -> usize {
        if self.chapter_loader.is_some() {
            self.chapter_count
        } else {
            self.chapters.len()
        }
    }

    /// Returns chapter `index`, loading it lazily if needed.
    pub fn chapter(&self, index: usize) -> Option<Rc<Chapter>> {
        if let Some(loader) = &self.chapter_loader {
            if let Some(ch) = self.loaded_chapters.borrow().get(&index) {
                return Some(Rc::clone(ch));
            }
            let (ch, imgs) = (loader.0)(index)?;
            self.lazy_images.borrow_mut().extend(imgs);
            let rc = Rc::new(ch);
            self.loaded_chapters
                .borrow_mut()
                .insert(index, Rc::clone(&rc));
            return Some(rc);
        }
        self.chapters.get(index).cloned().map(Rc::new)
    }

    /// The layout of a chapter at these settings, cached until the settings change.
    pub fn layout(&self, chapter: usize, settings: &Settings) -> Option<Rc<Layout>> {
        let mut cache = self.layouts.borrow_mut();
        if cache.settings.as_ref() != Some(settings) {
            cache.settings = Some(*settings);
            cache.chapters.clear();
        }
        if let Some(l) = cache.chapters.get(&chapter) {
            return Some(Rc::clone(l));
        }
        drop(cache);

        let content_eager = self.chapters.get(chapter);
        let content_lazy = if content_eager.is_none() {
            self.chapter(chapter)
        } else {
            None
        };
        let content = content_eager.or(content_lazy.as_deref())?;
        let eager_images = &self.images;
        let lazy_images = self.lazy_images.borrow();
        let layout = Rc::new(paginate(
            content,
            settings,
            &mut RuneMeasure(settings.typography.face),
            &|p| {
                eager_images
                    .get(p)
                    .copied()
                    .or_else(|| lazy_images.get(p).copied())
            },
        ));
        drop(lazy_images);
        self.layouts
            .borrow_mut()
            .chapters
            .insert(chapter, Rc::clone(&layout));
        Some(layout)
    }

    /// An image of the book, decoded once through Rune's cache (decoding runs off the UI thread;
    /// a pending image draws nothing and wakes the app when ready).
    pub fn image(&self, path: &str, cache: &rune::ImageCache) -> Option<rune::image::Image> {
        if let Some(img) = self.decoded.borrow().get(path) {
            return Some(img.clone());
        }
        let bytes = (self.resources.as_ref()?.0)(path)?;
        let img = cache.load(bytes);
        self.decoded
            .borrow_mut()
            .insert(path.to_owned(), img.clone());
        Some(img)
    }

    /// True when every image asked for so far has decoded (or failed). Headless snapshots wait
    /// on this.
    pub fn images_ready(&self) -> bool {
        self.decoded
            .borrow()
            .values()
            .all(|i| i.is_ready() || i.error().is_some())
    }

    /// The settings of the last layout drawn, which page turns reuse.
    pub fn last_settings(&self) -> Option<Settings> {
        self.layouts.borrow().settings
    }

    /// Moves a page forward or back, across chapter ends. Returns false at either end of the book.
    pub fn turn(&mut self, turn: Turn) -> bool {
        let Some(settings) = self.last_settings() else {
            return false;
        };
        let Some(layout) = self.layout(self.at.chapter, &settings) else {
            return false;
        };
        let page = layout.page_of(self.at.pos);
        let next = match turn {
            Turn::Forward if page + 1 < layout.pages.len() => Some(Spot {
                chapter: self.at.chapter,
                pos: layout.pages[page + 1].start,
            }),
            Turn::Forward if self.at.chapter + 1 < self.chapter_count() => Some(Spot {
                chapter: self.at.chapter + 1,
                pos: Position::default(),
            }),
            Turn::Back if page > 0 => Some(Spot {
                chapter: self.at.chapter,
                pos: layout.pages[page - 1].start,
            }),
            Turn::Back if self.at.chapter > 0 => {
                let chapter = self.at.chapter - 1;
                let pos = self
                    .layout(chapter, &settings)
                    .and_then(|l| l.pages.last().map(|p| p.start))
                    .unwrap_or_default();
                Some(Spot { chapter, pos })
            }
            _ => None,
        };
        match next {
            Some(spot) => {
                self.at = spot;
                true
            }
            None => false,
        }
    }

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
        let last = end.map_or(chapter.blocks.len().saturating_sub(1), |e| e.block);
        let mut words = 0usize;
        for (b, block) in chapter
            .blocks
            .iter()
            .enumerate()
            .take(last + 1)
            .skip(start.block)
        {
            let Some(text) = block.text() else { continue };
            let from = if b == start.block { start.byte } else { 0 };
            let to = match end {
                Some(e) if e.block == b => e.byte,
                _ => text.len(),
            };
            words += text
                .get(from..to)
                .map_or(0, |t| t.split_whitespace().count());
        }
        u32::try_from(words).unwrap_or(u32::MAX)
    }

    /// Fraction of the book before `at` (N5). Uses characters for eager books and uncompressed
    /// spine byte weights for lazy books so progress never forces parsing the whole book.
    pub fn progress(&self) -> f32 {
        if self.total_weight == 0 {
            return 0.0;
        }
        let before = self
            .weights_before
            .get(self.at.chapter)
            .copied()
            .unwrap_or(0);
        if self.chapter_loader.is_some() {
            let ch_w = self
                .chapter_weights
                .get(self.at.chapter)
                .copied()
                .unwrap_or(0);
            let within = self
                .loaded_chapters
                .borrow()
                .get(&self.at.chapter)
                .map_or(0, |ch| {
                    let total = ch.char_count();
                    if total == 0 {
                        return 0;
                    }
                    let done: usize = ch
                        .blocks
                        .iter()
                        .take(self.at.pos.block)
                        .filter_map(folio_doc::Block::text)
                        .map(|t| t.chars().count())
                        .sum();
                    ch_w.saturating_mul(done) / total
                });
            return ratio(before + within, self.total_weight);
        }
        let Some(chapter) = self.chapters.get(self.at.chapter) else {
            return 1.0;
        };
        let within: usize = chapter
            .blocks
            .iter()
            .take(self.at.pos.block)
            .filter_map(folio_doc::Block::text)
            .map(|t| t.chars().count())
            .sum();
        ratio(before + within, self.total_weight)
    }

    /// Rounded reading progress (`0..=100`) without lossy float casts.
    #[must_use]
    pub fn progress_percent(&self) -> u8 {
        let clamped = (self.progress().clamp(0.0, 1.0) * 100.0).round();
        (0u8..=100)
            .find(|&p| f32::from(p) >= clamped)
            .unwrap_or(100)
    }
}

/// `part / whole` to a ten-thousandth, which is plenty for a progress bar.
fn ratio(part: usize, whole: usize) -> f32 {
    let parts = part.min(whole).saturating_mul(10_000) / whole.max(1);
    f32::from(u16::try_from(parts).unwrap_or(10_000)) / 10_000.0
}
