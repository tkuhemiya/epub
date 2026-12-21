//! Opening books: into the library (DoD L7b), parsed, at the saved position (N4).

use std::cell::RefCell;
use std::collections::HashMap;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use folio_core::{Face, History, PageRead, ThemeMode, Typography, local_day};
use folio_doc::{Position, Styling};
use folio_epub::Epub;
use folio_library::{Library, LoggedPage, SavedSpot, sha256_hex};
use folio_ui::{Book, Resources, Shelf, Spot, State};

/// Android-style application id, which names the data directory on desktop.
const APP_ID: &str = "dev.folio.reader";

/// The library in the app's data directory.
pub fn library() -> Option<Library> {
    rune::dirs::AppDirs::new(APP_ID).map(|d| Library::new(d.data().join("library")))
}

/// Saves positions into the library on every page turn, and logs each page read (DoD R1).
#[derive(Debug)]
pub struct LibraryShelf {
    pub library: Library,
    /// The book on screen and when its current page appeared (unix seconds).
    shown: RefCell<Option<(String, i64)>>,
}

impl LibraryShelf {
    pub fn new(library: Library) -> Self {
        Self {
            library,
            shown: RefCell::new(None),
        }
    }
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0))
}

/// The phone's offset from UTC at `secs`, daylight saving included.
fn offset_at(secs: i64) -> i32 {
    rune::LocalTime::at(secs.saturating_mul(1000)).offset
}

impl Shelf for LibraryShelf {
    fn book_opened(&self, book: &str) {
        *self.shown.borrow_mut() = Some((book.to_owned(), now_secs()));
    }

    fn page_read(&self, book: &str, title: &str, words: u32) {
        let now = now_secs();
        let shown = self.shown.replace(Some((book.to_owned(), now)));
        // Time is only known from when this book's page appeared.
        let Some((on_screen, since)) = shown.filter(|(b, _)| b == book) else {
            return;
        };
        let page = LoggedPage {
            at: since,
            offset: offset_at(since),
            dwell_secs: u32::try_from((now - since).max(0)).unwrap_or(u32::MAX),
            words,
            book: on_screen,
            title: title.to_owned(),
        };
        // A page that fails to log is lost from the chart; reading goes on.
        let _logged = self.library.log_page(&page);
    }

    fn history(&self) -> Option<History> {
        let reads: Vec<PageRead> = self
            .library
            .reading_log()
            .into_iter()
            .map(|p| PageRead {
                at: p.at,
                offset: p.offset,
                dwell_secs: p.dwell_secs,
                words: p.words,
                book: p.book,
                title: p.title,
            })
            .collect();
        let now = now_secs();
        Some(History::new(&reads, local_day(now, offset_at(now))))
    }

    fn save_spot(&self, book: &str, spot: Spot) {
        let saved = SavedSpot {
            chapter: spot.chapter,
            block: spot.pos.block,
            byte: spot.pos.byte,
        };
        // A failed save keeps the previous position; nothing useful to show mid-page.
        let _kept_previous = self.library.save_spot(book, saved);
    }

    fn save_prefs(&self, theme: ThemeMode, typography: Typography) {
        // A failed write keeps the last saved theme; the current session already has the pick.
        let _kept_previous = self.library.save_prefs(theme.id(), typography.face.id());
    }

    fn prefs(&self) -> Option<(ThemeMode, Typography)> {
        let (theme, face) = self.library.prefs()?;
        let theme = ThemeMode::from_id(&theme)?;
        let face = Face::from_id(&face)?;
        Some((
            theme,
            Typography {
                face,
                ..Typography::default()
            },
        ))
    }
}

/// Opens a book from a local path. `library` is None for scenes and snapshots, which must not
/// write to the user's library.
///
/// # Errors
/// When the file can't be read or isn't an EPUB.
pub fn open_path(s: &mut State, library: Option<&Library>, path: &Path) -> Result<(), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    open_bytes(s, library, bytes)
}

/// Opens a book from its bytes: adds it to the library (deduplicated by content hash), parses
/// it, and restores the saved position.
///
/// # Errors
/// When the bytes aren't a readable EPUB, or the library copy can't be written.
pub fn open_bytes(s: &mut State, library: Option<&Library>, bytes: Vec<u8>) -> Result<(), String> {
    let id = match library {
        Some(lib) => lib.add(&bytes).map_err(|e| e.to_string())?,
        None => sha256_hex(&bytes),
    };
    let container = Epub::open(Cursor::new(bytes.clone())).map_err(|e| e.to_string())?;
    let loaded = folio_library::load(bytes, Styling::Publisher)?;
    let images: HashMap<String, (f32, f32)> = loaded
        .images
        .into_iter()
        .map(|(path, (w, h))| (path, (pixels(w), pixels(h))))
        .collect();
    let mut book = Book::new(id, loaded.title, loaded.chapters, images);
    let container = RefCell::new(container);
    book.resources = Some(Resources(Rc::new(move |path: &str| {
        container.borrow_mut().resource(path).ok()
    })));
    if let Some(saved) = library.and_then(|l| l.spot(&book.id)) {
        let last = book.chapters.len().saturating_sub(1);
        book.at = Spot {
            chapter: saved.chapter.min(last),
            pos: Position {
                block: saved.block,
                byte: saved.byte,
            },
        };
    }
    if let Some(shelf) = &s.shelf {
        shelf.book_opened(&book.id);
    }
    if let Some(lib) = library {
        // Not reopening it next time is the only cost of a failed write.
        let _remembered = lib.set_last(&book.id);
    }
    s.book = Some(book);
    s.menu = false;
    Ok(())
}

/// A URL Android or the desktop handed us, as a local path when it is one.
pub fn local_path(url: &str) -> Option<PathBuf> {
    if let Some(rest) = url.strip_prefix("file://") {
        return Some(PathBuf::from(rest));
    }
    (!url.contains("://")).then(|| PathBuf::from(url))
}

fn pixels(n: u32) -> f32 {
    f32::from(u16::try_from(n).unwrap_or(u16::MAX))
}
