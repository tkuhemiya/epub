//! Everything the UI draws from, and the changes the reader makes to it. Moving through a book is
//! in `flow.rs`, selecting and highlighting in `select.rs`.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io::Read;
use std::rc::Rc;

use folio_core::pace::Smooth;
use folio_core::{
    Clock, Face, Formatting, ImportedFace, Look, Settings as Prefs, Sort, Status, ThemeMode,
    TurnWatch, Typography,
};
use folio_layout::{Geometry, Settings};
use rune::TextEdit;

use crate::book::Spot;
use crate::find::Hit;
use crate::flow::Popup;
use crate::select::{NoteEdit, Selection};
use crate::shelf::{Import, LibraryBook, Shelf};
use crate::{Activity, Book, PageMove, fonts};

/// Millimetres per logical point on a Galaxy S24 FE: 1080 px across at about 385 ppi, 2.625 px
/// per point.
pub const MM_PER_POINT: f32 = 25.4 / (385.0 / 2.625);

/// A sheet over the lower part of the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    Contents,
    Search,
    Notes,
    Text,
    /// Your own page and text colours (V2).
    Colours,
    Light,
    Settings,
}

/// What the home screen is showing of the library (DoD L8).
#[derive(Debug, Default)]
pub struct Browse {
    pub query: TextEdit,
    pub sort: Sort,
    pub status: Option<Status>,
    pub collection: Option<String>,
    /// The book whose status and collections are being changed.
    pub editing: Option<String>,
    pub new_collection: TextEdit,
}

/// Search in the open book (N8).
#[derive(Debug, Default)]
pub struct Search {
    pub query: TextEdit,
    pub hits: Vec<Hit>,
    /// What `hits` answers.
    pub done: String,
}

#[derive(Debug, Default)]
pub struct State {
    /// How the page looks now: the open book's own look, or the default.
    pub look: Look,
    /// Settings every book shares, with the default look.
    pub prefs: Prefs,
    /// The last book Android asked us to open (a `content://` or `file://` URI).
    pub opened: Option<String>,
    /// A message for the reader: a book that couldn't be opened (DoD L7), an export that's done.
    pub open_error: Option<String>,
    /// Books in the library, most recently opened first (DoD L8).
    pub library: Vec<LibraryBook>,
    pub browse: Browse,
    pub book: Option<Book>,
    /// The reading menu, opened by a centre tap.
    pub menu: bool,
    pub panel: Option<Panel>,
    pub shelf: Option<Rc<dyn Shelf>>,
    /// Rune's image cache, created in `setup` with the app's waker.
    pub images: Option<Images>,
    pub covers: RefCell<HashMap<String, Option<rune::image::Image>>>,
    /// The last page turn, which the page transition follows.
    pub last_move: PageMove,
    /// The reader has moved since the book opened, so the page says its number for a while (N5).
    pub moved: bool,
    /// The reading activity screen, when open (DoD P1).
    pub activity: Option<Activity>,
    /// Places jumped from, latest last (DoD N6).
    pub jumps: Vec<Spot>,
    /// Pages turned since the last jump; the way back leaves the page after a few.
    pub since_jump: u32,
    pub popup: Option<Popup>,
    pub selection: Option<Selection>,
    pub note: Option<NoteEdit>,
    pub search: Search,
    /// Fonts the reader added (DoD T11).
    pub fonts: Vec<ImportedFace>,
    /// Brightness when an edge swipe began, while it lasts (V7).
    pub dimming: Option<f32>,
    pub turns: TurnWatch,
    /// Words a minute for the open book, asked for when it opens and as pages are read (P5).
    pub pace: Cell<Option<f32>>,
    /// Time left in the chapter and in the book, kept from jumping up (P6).
    pub left: Cell<(Smooth, Smooth)>,
    pub scroll: Scrolling,
    /// Where the scrubber is held, until it is let go (N5).
    pub scrub: Option<f32>,
    /// The search result gone to, marked until the page turns: where it starts, and the byte
    /// it ends at (N8).
    pub found: Option<(Spot, usize)>,
    /// Asked before deleting the reading log (R6).
    pub confirm_delete: bool,
}

/// Where continuous scroll is (DoD N1).
#[derive(Debug, Default)]
pub struct Scrolling {
    /// Points down the chapter.
    pub y: f32,
    /// The saved place still has to be scrolled to.
    pub placed: bool,
    pub drawn_progress: f32,
    /// When the place was last kept, in Unix milliseconds.
    pub saved_ms: i64,
    /// Where the screenful being read began, for the reading log.
    pub mark: Option<Spot>,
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

/// Seconds as whole milliseconds, up to a day.
pub fn whole_ms(secs: f32) -> i64 {
    let wait = std::time::Duration::try_from_secs_f32(secs.clamp(0.0, 86_400.0));
    wait.ok()
        .and_then(|d| i64::try_from(d.as_millis()).ok())
        .unwrap_or(0)
}

/// The clock the light schedule runs on, from Unix milliseconds.
pub fn clock(unix_ms: i64) -> Clock {
    Clock::at(
        unix_ms.div_euclid(1000),
        rune::LocalTime::at(unix_ms).offset,
    )
}

impl State {
    /// Called when Android hands the app a file (DoD L7).
    pub fn open_url(&mut self, url: &str) {
        self.opened = Some(url.to_owned());
    }

    /// Body font size in points for the x-height target (DoD T1), in the chosen face (T3).
    /// The theme has no say in it (V4).
    pub fn font_size(&self) -> f32 {
        self.look.typography.x_height_mm / MM_PER_POINT / fonts::x_height(self.look.typography.face)
    }

    /// The page settings for a window, which pagination depends on. Nothing here may come from
    /// the theme: the same words stay on the same page in every one (V4, N3).
    pub fn page_settings(
        &self,
        width: f32,
        height: f32,
        safe_top: f32,
        safe_bottom: f32,
    ) -> Settings {
        let typography = self.look.typography;
        let font_size = self.font_size();
        Settings {
            geometry: Geometry {
                width,
                height,
                inset_top: safe_top + 28.0,
                inset_bottom: safe_bottom + 36.0,
            },
            typography,
            font_size,
            char_width: fonts::char_width(&typography, font_size),
            formatting: self.look.formatting,
            scroll: self.look.scroll,
            language: self.book.as_ref().and_then(|b| b.about.language),
        }
    }

    /// Changes how the page looks: this book's look while one is open, the default otherwise.
    pub fn restyle(&mut self, change: impl FnOnce(&mut Look)) {
        let before = self.look;
        self.try_look(change);
        if self.look != before {
            self.keep_look();
        }
    }

    /// Changes how the page looks without saving it yet: a slider still moving.
    pub fn try_look(&mut self, change: impl FnOnce(&mut Look)) {
        let before = self.look;
        change(&mut self.look);
        let recoloured = Look {
            theme: self.look.theme,
            ..before
        };
        if self.look == recoloured {
            // Only the colours changed, so nothing moves (V4).
            return;
        }
        self.scroll.placed = false;
        self.selection = None;
        if let Some(book) = &mut self.book {
            book.set_formatting(self.look.formatting);
        }
    }

    /// Saves the look on screen as this book's, or as the default when none is open.
    pub fn keep_look(&mut self) {
        let Some(book) = &mut self.book else {
            self.prefs.look = self.look;
            self.save_prefs();
            return;
        };
        book.about.look = Some(self.look);
        if let Some(shelf) = &self.shelf {
            shelf.save_look(&book.id, Some(&self.look));
            shelf.save_spot(&book.id, book.at);
        }
    }

    pub fn set_theme(&mut self, theme: ThemeMode) {
        self.restyle(|l| l.theme = theme);
    }

    pub fn set_face(&mut self, face: Face) {
        self.restyle(|l| l.typography.face = face);
    }

    pub fn set_type(&mut self, change: impl FnOnce(Typography) -> Typography) {
        self.restyle(|l| l.typography = change(l.typography));
    }

    pub fn set_formatting(&mut self, formatting: Formatting) {
        self.restyle(|l| l.formatting = formatting);
    }

    /// Makes this book's look the default, for every book without one of its own.
    pub fn use_for_all(&mut self) {
        self.prefs.look = self.look;
        self.save_prefs();
        if let Some(book) = &mut self.book {
            book.about.look = None;
            if let Some(shelf) = &self.shelf {
                shelf.save_look(&book.id, None);
            }
        }
        self.open_error = Some("Every book without its own look now uses this one.".to_owned());
    }

    /// Changes the settings every book shares.
    pub fn adjust(&mut self, change: impl FnOnce(&mut Prefs)) {
        change(&mut self.prefs);
        self.save_prefs();
    }

    pub fn save_prefs(&self) {
        if let Some(shelf) = &self.shelf {
            shelf.save_settings(&self.prefs);
        }
    }

    /// Applies settings loaded from the shelf.
    pub fn apply_prefs(&mut self, prefs: Prefs) {
        self.prefs = prefs;
        let own = self.book.as_ref().and_then(|b| b.about.look);
        self.look = own.unwrap_or(prefs.look);
    }

    /// Hide system bars and keep the screen on: a book is on screen, not the activity chart (A1, A5).
    #[must_use]
    pub fn reading_chrome(&self) -> bool {
        self.book.is_some() && self.activity.is_none()
    }

    /// A page and nothing over it, where a stray touch would turn it (I3).
    #[must_use]
    pub fn bare_page(&self) -> bool {
        self.reading_chrome()
            && !self.menu
            && self.panel.is_none()
            && self.popup.is_none()
            && self.selection.is_none()
            && self.note.is_none()
    }

    /// Shows a book that has just been opened, in its own look or the default.
    pub fn show_book(&mut self, mut book: Book) {
        self.look = book.about.look.unwrap_or(self.prefs.look);
        book.set_formatting(self.look.formatting);
        // Silence lasts a session; a new one starts by the standing choice (A2).
        if self.book.is_none() {
            self.prefs.quiet.on = self.prefs.quiet.always;
        }
        self.book = Some(book);
        self.close_sheets();
        self.activity = None;
        self.opened = None;
        self.open_error = None;
        self.jumps.clear();
        self.moved = false;
        self.pace.set(None);
        self.left.take();
        self.turns = TurnWatch::default();
        self.scroll = Scrolling::default();
        self.search = Search::default();
    }

    pub fn close_sheets(&mut self) {
        self.menu = false;
        self.panel = None;
        self.popup = None;
        self.selection = None;
        self.note = None;
        self.scrub = None;
        self.confirm_delete = false;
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
        self.save_place();
        if let Some(book) = &self.book
            && let Some(store) = &self.shelf
        {
            store.save_progress(&book.id, book.progress_percent());
        }
        self.book = None;
        self.look = self.prefs.look;
        self.prefs.quiet.on = false;
        self.close_sheets();
        self.activity = None;
        self.open_error = None;
        self.refresh_library();
    }

    /// Opens a previously opened book from its home-screen card (DoD L7b, N4).
    pub fn open_library_book(&mut self, id: &str) {
        let Some(store) = self.shelf.clone() else {
            return;
        };
        if let Some(book) = store.load_book(id) {
            self.show_book(book);
        } else {
            self.open_error = Some("That file could not be read.".to_owned());
        }
    }

    /// Opens the reading activity screen with the history the app has logged (DoD P1).
    pub fn open_activity(&mut self) {
        self.close_sheets();
        self.load_activity();
    }

    fn load_activity(&mut self) {
        let history = self.shelf.as_ref().and_then(|s| s.history());
        self.activity = Some(Activity {
            history: history.unwrap_or_default(),
            selected: None,
            fixed: self.prefs.fixed_shades,
        });
    }

    /// Deletes the reading log, chart and all (R6).
    pub fn delete_log(&mut self) {
        if let Some(shelf) = &self.shelf {
            shelf.delete_log();
        }
        self.confirm_delete = false;
        self.pace.set(None);
        if self.activity.is_some() {
            self.load_activity();
        }
        self.open_error = Some("The reading log is deleted.".to_owned());
    }

    /// Takes in a file the reader picked, and shows what came of it.
    pub fn import(&mut self, what: Import, name: &str, file: &mut dyn Read) {
        let Some(store) = self.shelf.clone() else {
            return;
        };
        let answer = if what == Import::Font {
            self.import_font(store.as_ref(), file)
        } else {
            store.import(what, name, file, self.book.as_mut())
        };
        if answer.is_ok() && what == Import::Backup {
            // What was open may not be what the backup holds.
            self.book = None;
            self.close_sheets();
            self.load_fonts();
            if let Some(prefs) = store.settings() {
                self.apply_prefs(prefs);
            }
        }
        self.refresh_library();
        self.open_error = Some(answer.unwrap_or_else(|e| e));
    }

    /// Keeps a font, registers it and sets the page in it (T11).
    fn import_font(&mut self, store: &dyn Shelf, file: &mut dyn Read) -> Result<String, String> {
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)
            .map_err(|_| "That file could not be read.".to_owned())?;
        if rune::text::add_font(bytes.clone()).is_empty() {
            return Err("That file is not a font Folio can read.".to_owned());
        }
        let id = store.save_font(&bytes)?;
        let font = self.add_font(&id, &bytes);
        let font = font.ok_or_else(|| "That font could not be read.".to_owned())?;
        self.set_face(Face::Imported(font));
        Ok(format!("Reading in {}.", font.family))
    }

    /// Registers the fonts the shelf keeps, so settings can name them.
    pub fn load_fonts(&mut self) {
        let kept = self.shelf.as_ref().map(|s| s.fonts()).unwrap_or_default();
        for (id, bytes) in kept {
            self.add_font(&id, &bytes);
        }
    }

    fn add_font(&mut self, id: &str, bytes: &[u8]) -> Option<ImportedFace> {
        let font = fonts::import_face(id, bytes)?;
        if !self.fonts.iter().any(|f| f.id == font.id) {
            self.fonts.push(font);
        }
        Some(font)
    }
}
