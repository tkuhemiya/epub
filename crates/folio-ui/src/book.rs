//! An open book and where the reader is in it, with page turning (DoD N1, N3, N4). What it says
//! about places (progress, contents, words left) is in `place.rs`, searching in `find.rs`.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use folio_core::{Formatting, Highlight, Look};
use folio_doc::{Chapter, Position, Styling, book_cfi};
use folio_layout::{English, Layout, Settings, paginate};

use crate::measure::RuneMeasure;

/// How long a page stays up before the chapter after it is laid out: past the end of a turn.
const STILL_MS: i64 = 400;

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
pub type LoadChapter = dyn Fn(usize, Styling) -> Option<(Chapter, HashMap<String, (f32, f32)>)>;

#[derive(Clone)]
pub struct ChapterLoader(pub Rc<LoadChapter>);

impl std::fmt::Debug for ChapterLoader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ChapterLoader")
    }
}

/// A line of the table of contents (DoD L1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    pub title: String,
    pub depth: u8,
    pub chapter: usize,
    /// The element it points at, when that isn't the chapter's start.
    pub fragment: Option<String>,
}

/// What a book is besides its text.
#[derive(Debug, Clone, Default)]
pub struct About {
    pub author: String,
    /// The hyphenation dictionary for the book's language (T8).
    pub language: Option<English>,
    pub fiction: bool,
    pub contents: Vec<Heading>,
    /// Container path of each chapter, which links name.
    pub paths: Vec<String>,
    /// The look this book was given. None follows the default.
    pub look: Option<Look>,
    pub highlights: Vec<Highlight>,
}

/// A book, parsed (eagerly or lazily per chapter) and ready to lay out.
#[derive(Debug)]
pub struct Book {
    /// Content hash, the book's identity in the library (DoD L7b).
    pub id: String,
    pub title: String,
    pub about: About,
    /// Where the reader is. Changes only when the reader turns or jumps, never on relayout, so a
    /// rotate-and-back lands on the same page (N3).
    pub at: Spot,
    /// Cumulative weight (characters for eager books, bytes for lazy ones) before each chapter.
    pub(crate) weights_before: Vec<usize>,
    pub(crate) weights: Vec<usize>,
    pub(crate) total_weight: usize,
    layouts: RefCell<Layouts>,
    /// The page on screen, and since when.
    still: Cell<Option<(Spot, i64)>>,
    /// When something was last over the page, in Unix milliseconds.
    covered: Cell<i64>,
    /// Loads chapters; without one they were all there from the start.
    loader: Option<ChapterLoader>,
    pub(crate) loaded: RefCell<HashMap<usize, Rc<Chapter>>>,
    /// Pixel sizes of images by their path in the book.
    images: RefCell<HashMap<String, (f32, f32)>>,
    styling: Styling,
    /// Where image bytes come from, when the app provides them.
    pub resources: Option<Resources>,
    decoded: RefCell<HashMap<String, rune::image::Image>>,
    /// Families registered for the book's own fonts, by their names in its CSS (L1).
    fonts: RefCell<HashMap<String, Option<&'static str>>>,
    /// Words read out of weight read, over the chapters loaded so far.
    pub(crate) density: Cell<Option<f32>>,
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
        let weights = chapters.iter().map(Chapter::char_count).collect();
        let mut book = Self::with_weights(id, title, weights, None);
        book.loaded = RefCell::new(chapters.into_iter().map(Rc::new).enumerate().collect());
        book.images = RefCell::new(images);
        book
    }

    /// Creates a lazily-loaded book where chapters parse on demand instead of blocking open (Q3).
    #[must_use]
    pub fn new_lazy(
        id: String,
        title: String,
        chapter_sizes: Vec<usize>,
        loader: ChapterLoader,
    ) -> Self {
        Self::with_weights(id, title, chapter_sizes, Some(loader))
    }

    fn with_weights(
        id: String,
        title: String,
        weights: Vec<usize>,
        loader: Option<ChapterLoader>,
    ) -> Self {
        let mut weights_before = Vec::with_capacity(weights.len());
        let mut total = 0;
        for w in &weights {
            weights_before.push(total);
            total += w;
        }
        Self {
            id,
            title,
            about: About {
                language: Some(English::American),
                ..About::default()
            },
            at: Spot::default(),
            weights_before,
            weights,
            total_weight: total,
            layouts: RefCell::default(),
            still: Cell::default(),
            covered: Cell::new(i64::MIN),
            loader,
            loaded: RefCell::default(),
            images: RefCell::default(),
            styling: Styling::Publisher,
            resources: None,
            decoded: RefCell::default(),
            fonts: RefCell::default(),
            density: Cell::new(None),
        }
    }

    /// Number of chapters (spine items) in the book.
    #[must_use]
    pub fn chapter_count(&self) -> usize {
        self.weights.len()
    }

    /// Returns chapter `index`, loading it lazily if needed.
    pub fn chapter(&self, index: usize) -> Option<Rc<Chapter>> {
        if let Some(ch) = self.loaded.borrow().get(&index) {
            return Some(Rc::clone(ch));
        }
        if index >= self.chapter_count() {
            return None;
        }
        let (chapter, images) = (self.loader.as_ref()?.0)(index, self.styling)?;
        self.images.borrow_mut().extend(images);
        let chapter = Rc::new(chapter);
        self.loaded.borrow_mut().insert(index, Rc::clone(&chapter));
        self.density.set(None);
        Some(chapter)
    }

    /// Applies or drops the book's own CSS (L3), staying on the same words: a chapter's blocks
    /// can differ between the two, its CFIs don't.
    pub fn set_formatting(&mut self, formatting: Formatting) {
        let styling = if formatting == Formatting::Plain {
            Styling::Plain
        } else {
            Styling::Publisher
        };
        if styling == self.styling || self.loader.is_none() {
            return;
        }
        let chapter = self.at.chapter;
        let place = self
            .chapter(chapter)
            .and_then(|c| book_cfi(chapter, &c, self.at.pos));
        self.styling = styling;
        self.loaded.borrow_mut().clear();
        self.layouts.borrow_mut().chapters.clear();
        self.at.pos = self
            .chapter(chapter)
            .zip(place)
            .and_then(|(c, cfi)| c.position_of_cfi(&cfi))
            .unwrap_or_default();
    }

    /// Parses the first chapters in a given styling, before anything has been loaded.
    #[must_use]
    pub fn styled(mut self, formatting: Formatting) -> Self {
        if formatting == Formatting::Plain && self.loader.is_some() {
            self.styling = Styling::Plain;
        }
        self
    }

    /// The layout of a chapter at these settings, cached until the settings change.
    pub fn layout(&self, chapter: usize, settings: &Settings) -> Option<Rc<Layout>> {
        {
            let mut cache = self.layouts.borrow_mut();
            if cache.settings.as_ref() != Some(settings) {
                cache.settings = Some(*settings);
                cache.chapters.clear();
            }
            if let Some(l) = cache.chapters.get(&chapter) {
                return Some(Rc::clone(l));
            }
        }
        let content = self.chapter(chapter)?;
        let layout = Rc::new(self.lay_out(&content, settings));
        self.layouts
            .borrow_mut()
            .chapters
            .insert(chapter, Rc::clone(&layout));
        Some(layout)
    }

    /// A chapter a turn could soon lead to that isn't laid out yet: the next one near the end of
    /// this one, the one before at its start.
    fn unready(&self, layout: &Layout) -> Option<usize> {
        let page = layout.page_of(self.at.pos);
        let next = self.at.chapter + 1;
        let next = (page + 3 >= layout.pages.len() && next < self.chapter_count()).then_some(next);
        let before = self.at.chapter.checked_sub(1).filter(|_| page == 0);
        let ready = self.layouts.borrow();
        let mut around = next.into_iter().chain(before);
        around.find(|chapter| !ready.chapters.contains_key(chapter))
    }

    /// Since when this page has been on screen, in Unix milliseconds. `now` starts a new one.
    pub(crate) fn still_since(&self, now: i64) -> i64 {
        let since = match self.still.get() {
            Some((at, since)) if at == self.at => since,
            _ => now,
        };
        self.still.set(Some((self.at, since)));
        since
    }

    /// The menu or a sheet is over the page: the work of [`Self::get_ready`] would make it stutter,
    /// so that waits until the page has been bare for a while again.
    pub(crate) fn covered(&self, now: i64) {
        self.covered.set(now);
    }

    /// Lays out the chapter a turn may lead to while the reader is reading, so the turn doesn't
    /// wait for it (Q2, Q3). Returns when to ask again, in Unix milliseconds.
    pub(crate) fn get_ready(&self, layout: &Layout, settings: &Settings, now: i64) -> Option<i64> {
        let since = self.still_since(now).max(self.covered.get());
        let chapter = self.unready(layout)?;
        if now < since + STILL_MS {
            return Some(since + STILL_MS);
        }
        self.layout(chapter, settings);
        self.unready(layout).map(|_| now + STILL_MS)
    }

    /// Lays out blocks of this book, without keeping the result: a note's popup.
    pub fn lay_out(&self, content: &Chapter, settings: &Settings) -> Layout {
        let mut measure = self.measure(content, settings);
        let images = self.images.borrow();
        paginate(content, settings, &mut measure, &|p| images.get(p).copied())
    }

    /// Measures a chapter's text in the faces it is drawn in.
    pub fn measure(&self, content: &Chapter, settings: &Settings) -> RuneMeasure {
        let own = settings.formatting == Formatting::Publisher;
        RuneMeasure {
            face: settings.typography.face,
            fonts: if own {
                self.own_fonts(content)
            } else {
                Rc::default()
            },
        }
    }

    /// The families of the book's own fonts, in the order the chapter numbers them, registered
    /// with Rune the first time they're needed. A font that can't be read leaves None, and its
    /// text falls back to the reader's face.
    pub fn own_fonts(&self, content: &Chapter) -> Rc<[Option<&'static str>]> {
        let mut known = self.fonts.borrow_mut();
        content
            .families
            .iter()
            .enumerate()
            .map(|(i, name)| {
                if let Some(family) = known.get(name) {
                    return *family;
                }
                let files = content
                    .fonts
                    .iter()
                    .filter(|f| usize::from(f.family) == i)
                    .filter_map(|f| (self.resources.as_ref()?.0)(&f.path));
                let mut family = None;
                for bytes in files {
                    let names = rune::text::add_font(bytes);
                    if family.is_none() {
                        family = names.into_iter().next().map(crate::fonts::keep);
                    }
                }
                known.insert(name.clone(), family);
                family
            })
            .collect()
    }

    /// An image of the book, decoded once through Rune's cache (decoding runs off the UI thread;
    /// a pending image draws nothing and wakes the app when ready).
    pub fn image(&self, path: &str, cache: &rune::ImageCache) -> Option<rune::image::Image> {
        if let Some(img) = self.decoded.borrow().get(path) {
            return Some(img.clone());
        }
        // A drawing written into the text is its own source.
        let drawn = self
            .loaded
            .borrow()
            .values()
            .find_map(|c| c.drawings.get(path).cloned());
        let bytes = match drawn {
            Some(svg) => svg.into_bytes(),
            None => (self.resources.as_ref()?.0)(path)?,
        };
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

    /// Where a page turn leads, across chapter ends. None at either end of the book.
    pub fn turned(&self, turn: Turn) -> Option<Spot> {
        let settings = self.last_settings()?;
        let layout = self.layout(self.at.chapter, &settings)?;
        let page = layout.page_of(self.at.pos);
        let chapter = self.at.chapter;
        let here = |page: usize| {
            layout.pages.get(page).map(|p| Spot {
                chapter,
                pos: p.start,
            })
        };
        match turn {
            Turn::Forward => here(page + 1).or_else(|| {
                (chapter + 1 < self.chapter_count()).then(|| Spot {
                    chapter: chapter + 1,
                    pos: Position::default(),
                })
            }),
            Turn::Back if page > 0 => here(page - 1),
            Turn::Back => {
                let chapter = chapter.checked_sub(1)?;
                let pos = self
                    .layout(chapter, &settings)
                    .and_then(|l| l.pages.last().map(|p| p.start))
                    .unwrap_or_default();
                Some(Spot { chapter, pos })
            }
        }
    }

    /// Moves a page forward or back. Returns false at either end of the book.
    pub fn turn(&mut self, turn: Turn) -> bool {
        let next = self.turned(turn);
        if let Some(spot) = next {
            self.at = spot;
        }
        next.is_some()
    }
}
