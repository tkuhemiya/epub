//! Folio's screens, as Rune views. Under `rune dev`, edits to function bodies here patch live.

mod activity;
mod book;
mod fonts;
mod home;
mod measure;
mod reader;
mod style;
mod turn;

use std::rc::Rc;

use folio_core::{Face, History, ThemeMode, Typography};
use folio_layout::{Geometry, Settings};
use rune::{Align, Cx, El, el, text};

use crate::style::{CAPTION, color};

pub use activity::Activity;
pub use book::{Book, ChapterLoader, Resources, Spot, Turn};
pub use fonts::{FAMILIES, FONTS, measuring_fonts};
pub use measure::RuneMeasure;
pub use turn::PageMove;

/// A previously opened book shown as a card on the home screen (DoD L8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryBook {
    pub id: String,
    pub title: String,
    pub author: String,
    /// Reading progress percentage (`0..=100`).
    pub percent: u8,
}

/// Where reading positions go. The app implements it over its library; the UI only calls it.
pub trait Shelf: std::fmt::Debug {
    fn save_spot(&self, book: &str, spot: Spot);

    /// A book was opened: the first page's reading time starts now (DoD R1).
    fn book_opened(&self, _book: &str) {}

    /// A page was read and turned away from. The app timestamps it and logs it (DoD R1, P4).
    fn page_read(&self, _book: &str, _title: &str, _words: u32) {}

    /// The reading history for the activity screen (P1). None where nothing is logged.
    fn history(&self) -> Option<History> {
        None
    }

    /// Theme and type, so a relaunch keeps what you picked. Default is a no-op.
    fn save_prefs(&self, _theme: ThemeMode, _typography: Typography) {}

    /// Last saved theme and type, if any.
    fn prefs(&self) -> Option<(ThemeMode, Typography)> {
        None
    }

    /// Previously opened books for the home screen, most recent first (DoD L8).
    fn library_books(&self) -> Vec<LibraryBook> {
        Vec::new()
    }

    /// Loads a book from the library by id, restoring its saved position (DoD L7b, N4).
    fn load_book(&self, _id: &str) -> Option<Book> {
        None
    }

    /// Stores the book's reading progress percentage for its library card.
    fn save_progress(&self, _book: &str, _percent: u8) {}
}

/// Millimetres per logical point on a Galaxy S24 FE: 1080 px across at about 385 ppi, 2.625 px
/// per point.
pub const MM_PER_POINT: f32 = 25.4 / (385.0 / 2.625);

/// Everything the UI draws from.
#[derive(Debug, Default)]
pub struct State {
    pub theme: ThemeMode,
    /// The last book Android asked us to open (a `content://` or `file://` URI).
    pub opened: Option<String>,
    /// User-visible message when an incoming EPUB could not be opened (DoD L7).
    pub open_error: Option<String>,
    /// Previously opened books shown beneath the title on the home screen (DoD L8).
    pub library: Vec<LibraryBook>,
    pub book: Option<Book>,
    pub typography: Typography,
    /// The reading menu, opened by a centre tap.
    pub menu: bool,
    pub shelf: Option<Rc<dyn Shelf>>,
    /// Rune's image cache, created in `setup` with the app's waker.
    pub images: Option<Images>,
    /// The last page turn, which the page transition follows.
    pub last_move: PageMove,
    /// The reading activity screen, when open (DoD P1).
    pub activity: Option<Activity>,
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

    /// Body font size in points for the x-height target (DoD T1), in the chosen face (T3).
    /// Dark and Night are one step larger (DoD V4).
    pub fn font_size(&self, system_dark: bool) -> f32 {
        let mm = self.typography.x_height_mm * self.theme.palette(system_dark).size_scale();
        mm / MM_PER_POINT / fonts::x_height(self.typography.face)
    }

    /// The page settings for a window, which pagination depends on.
    pub fn page_settings(
        &self,
        width: f32,
        height: f32,
        safe_top: f32,
        safe_bottom: f32,
        system_dark: bool,
    ) -> Settings {
        Settings {
            geometry: Geometry {
                width,
                height,
                inset_top: safe_top + 28.0,
                inset_bottom: safe_bottom + 36.0,
            },
            typography: Typography {
                body_weight: self.theme.palette(system_dark).body_weight(),
                ..self.typography
            },
            font_size: self.font_size(system_dark),
        }
    }

    pub fn set_theme(&mut self, theme: ThemeMode) {
        self.theme = theme;
        self.persist_prefs();
    }

    pub fn set_face(&mut self, face: Face) {
        self.typography.face = face;
        self.persist_prefs();
    }

    fn persist_prefs(&self) {
        if let Some(shelf) = &self.shelf {
            shelf.save_prefs(self.theme, self.typography);
        }
    }

    /// Applies prefs loaded from the shelf (theme and face).
    pub fn apply_prefs(&mut self, theme: ThemeMode, typography: Typography) {
        self.theme = theme;
        self.typography = typography;
    }

    /// Hide system bars and keep the screen on: a book is on screen, not the activity chart (A1, A5).
    #[must_use]
    pub fn reading_chrome(&self) -> bool {
        self.book.is_some() && self.activity.is_none()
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
        // The strip under the text, where the progress bar is, opens the menu too.
        let progress = y > h - settings.geometry.inset_bottom;
        if centre || progress {
            self.menu = true;
            return;
        }
        let turn = if x < w * 0.3 {
            Turn::Back
        } else {
            Turn::Forward
        };
        self.turn_page(PageMove {
            turn,
            vertical: false,
        });
    }

    /// DoD I1: a finished swipe turns the page; left or up goes forward, right or down back.
    /// Returns false when the drag was too short to be a swipe (it is a tap then).
    pub fn swipe(&mut self, dx: f32, dy: f32) -> bool {
        let Some(m) = turn::swipe(dx, dy) else {
            return false;
        };
        if self.menu {
            self.menu = false;
        } else {
            self.turn_page(m);
        }
        true
    }

    fn turn_page(&mut self, m: PageMove) {
        let Some(book) = &mut self.book else { return };
        self.last_move = m;
        let words = book.words_on_page();
        if book.turn(m.turn)
            && let Some(store) = &self.shelf
        {
            store.save_spot(&book.id, book.at);
            store.save_progress(&book.id, book.progress_percent());
            store.page_read(&book.id, &book.title, words);
        }
    }

    /// Refreshes the home-screen library cards from the shelf.
    pub fn refresh_library(&mut self) {
        self.library = self
            .shelf
            .as_ref()
            .map(|s| s.library_books())
            .unwrap_or_default();
    }

    /// Returns to the home screen and shows the library cards (DoD L8).
    pub fn go_home(&mut self) {
        if let Some(book) = &self.book
            && let Some(store) = &self.shelf
        {
            store.save_progress(&book.id, book.progress_percent());
        }
        self.book = None;
        self.menu = false;
        self.activity = None;
        self.open_error = None;
        self.refresh_library();
    }

    /// Opens a previously opened book from its home-screen card (DoD L7b, N4).
    pub fn open_library_book(&mut self, id: &str) {
        let Some(store) = &self.shelf else { return };
        if let Some(book) = store.load_book(id) {
            self.book = Some(book);
            self.menu = false;
            self.activity = None;
            self.opened = None;
            self.open_error = None;
        } else {
            self.open_error = Some("That file could not be read.".to_owned());
        }
    }

    /// Opens the reading activity screen with the history the app has logged (DoD P1).
    pub fn open_activity(&mut self) {
        self.menu = false;
        let history = self
            .shelf
            .as_ref()
            .and_then(|s| s.history())
            .unwrap_or_default();
        self.activity = Some(Activity {
            history,
            selected: None,
        });
    }
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let page = if let Some(a) = &s.activity {
        activity::view(s, a, cx)
    } else {
        match &s.book {
            Some(book) => reader::view(s, book, cx),
            None => home::view(s, cx),
        }
    };
    let Some(msg) = s.open_error.as_deref() else {
        return page;
    };
    let (width, height) = cx.window_size();
    let [_, right, bottom, left] = cx.safe_area();
    let msg_w = (width - left - right - 48.0).max(0.0);
    let palette = s.theme.palette(cx.system_dark());
    let muted = color(palette.text).alpha(0.8);
    el().w_full().h_full().child(page).child(
        text(msg.to_owned())
            .key("open-error")
            .font(CAPTION)
            .color(muted)
            .wrap()
            .align(Align::Center)
            .w(msg_w)
            .absolute(left + 24.0, height - bottom - 96.0)
            .on_press(|s: &mut State| s.open_error = None),
    )
}

#[cfg(test)]
mod activity_tests;
#[cfg(test)]
mod reader_tests;
#[cfg(test)]
mod tests;
