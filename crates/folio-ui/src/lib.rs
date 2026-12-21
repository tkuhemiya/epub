//! Folio's screens, as Rune views. Under `rune dev`, edits to function bodies here patch live.

mod book;
mod home;
mod measure;
mod reader;
mod style;

use std::rc::Rc;

use folio_core::{ThemeMode, Typography};
use folio_layout::{Geometry, Settings};
use rune::{Cx, El};

pub use book::{Book, Resources, Spot, Turn};
pub use measure::RuneMeasure;

/// Where reading positions go. The app implements it over its library; the UI only calls it.
pub trait Shelf: std::fmt::Debug {
    fn save_spot(&self, book: &str, spot: Spot);
}

/// Millimetres per logical point on a Galaxy S24 FE: 1080 px across at about 385 ppi, 2.625 px
/// per point.
pub const MM_PER_POINT: f32 = 25.4 / (385.0 / 2.625);

/// x-height of Inter, Rune's bundled face, as a fraction of its size (1118 / 2048).
const INTER_X_HEIGHT: f32 = 0.546;

/// Everything the UI draws from.
#[derive(Debug, Default)]
pub struct State {
    pub theme: ThemeMode,
    /// The last book Android asked us to open (a `content://` or `file://` URI).
    pub opened: Option<String>,
    /// User-visible message when an incoming EPUB could not be opened (DoD L7).
    pub open_error: Option<String>,
    pub book: Option<Book>,
    pub typography: Typography,
    /// The reading menu, opened by a centre tap.
    pub menu: bool,
    pub shelf: Option<Rc<dyn Shelf>>,
    /// Rune's image cache, created in `setup` with the app's waker.
    pub images: Option<Images>,
}

/// Rune's image cache, wrapped so `State` can stay `Debug`.
pub struct Images(pub rune::ImageCache);

impl std::fmt::Debug for Images {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Images")
    }
}

/// `AppSpec::setup`: creates the image cache.
pub fn setup(s: &mut State, waker: rune::Waker) {
    s.images = Some(Images(rune::ImageCache::new(waker)));
}

impl State {
    /// Called when Android hands the app a file (DoD L7).
    pub fn open_url(&mut self, url: &str) {
        self.opened = Some(url.to_owned());
    }

    /// Body font size in points for the x-height target (DoD T1).
    pub fn font_size(&self) -> f32 {
        self.typography.x_height_mm / MM_PER_POINT / INTER_X_HEIGHT
    }

    /// The page settings for a window, which pagination depends on.
    pub fn page_settings(
        &self,
        width: f32,
        height: f32,
        safe_top: f32,
        safe_bottom: f32,
    ) -> Settings {
        Settings {
            geometry: Geometry {
                width,
                height,
                inset_top: safe_top + 28.0,
                inset_bottom: safe_bottom + 36.0,
            },
            typography: self.typography,
            font_size: self.font_size(),
        }
    }

    /// DoD I1: left 30% goes back, the centre opens the menu, the rest goes forward.
    pub fn tap(&mut self, x: f32, y: f32) {
        self.open_error = None;
        if self.menu {
            self.menu = false;
            return;
        }
        let Some(book) = &mut self.book else { return };
        let Some(settings) = book.last_settings() else {
            return;
        };
        let (w, h) = (settings.geometry.width, settings.geometry.height);
        let centre = x > w * 0.3 && x < w * 0.7 && y > h * 0.3 && y < h * 0.7;
        if centre {
            self.menu = true;
            return;
        }
        let turn = if x < w * 0.3 {
            Turn::Back
        } else {
            Turn::Forward
        };
        if book.turn(turn)
            && let Some(shelf) = &self.shelf
        {
            shelf.save_spot(&book.id, book.at);
        }
    }
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    match &s.book {
        Some(book) => reader::view(s, book, cx),
        None => home::view(s, cx),
    }
}

#[cfg(test)]
mod reader_tests;
#[cfg(test)]
mod tests;
