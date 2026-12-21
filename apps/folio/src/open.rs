//! Opening books: into the library (DoD L7b), parsed, at the saved position (N4).

use std::cell::RefCell;
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Cursor, Read, Seek};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use folio_core::{Face, History, PageRead, ThemeMode, Typography, local_day};
use folio_doc::{Position, Styling};
use folio_epub::Epub;
use folio_library::{BookMeta, Library, LoggedPage, SavedSpot, load_chapter, sha256_hex};
use folio_ui::{Book, ChapterLoader, LibraryBook, Resources, Shelf, Spot, State};

/// Copied from a `content://` URI by `FolioActivity` (DoD L7).
const INCOMING: &str = "incoming.epub";

/// Short enough to wrap on a phone (DoD L7).
pub const UNREADABLE: &str = "That file could not be read.";
pub const NOT_EPUB: &str = "That file is not a readable EPUB.";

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
        crate::chrome::frame(true, crate::chrome::now_ms());
    }

    fn page_read(&self, book: &str, title: &str, words: u32) {
        crate::chrome::page_turn(crate::chrome::now_ms());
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

    fn library_books(&self) -> Vec<LibraryBook> {
        self.library
            .entries()
            .into_iter()
            .map(|m| LibraryBook {
                id: m.id,
                title: m.title,
                author: m.author,
                percent: m.percent,
            })
            .collect()
    }

    fn load_book(&self, id: &str) -> Option<Book> {
        let file = File::open(self.library.book_path(id)).ok()?;
        let container = Epub::open(BufReader::new(file)).ok()?;
        let (book, author) = build_from_epub(Some(&self.library), id.to_owned(), container);
        record_open(&self.library, &book, &author);
        self.book_opened(&book.id);
        Some(book)
    }

    fn save_progress(&self, book: &str, percent: u8) {
        let _saved = self.library.save_percent(book, percent);
    }
}

/// Opens a book from a local path. `library` is None for scenes and snapshots, which must not
/// write to the user's library.
///
/// # Errors
/// When the file can't be read or isn't an EPUB.
pub fn open_path(s: &mut State, library: Option<&Library>, path: &Path) -> Result<(), String> {
    let bytes = std::fs::read(path).map_err(|_| UNREADABLE.to_owned())?;
    if path.file_name().is_some_and(|n| n == INCOMING) {
        let _removed = std::fs::remove_file(path);
    }
    open_bytes(s, library, bytes)
}

/// Opens a book from its bytes: adds it to the library (deduplicated by content hash), parses
/// it, and restores the saved position.
///
/// # Errors
/// When the bytes aren't a readable EPUB, or the library copy can't be written.
pub fn open_bytes(s: &mut State, library: Option<&Library>, bytes: Vec<u8>) -> Result<(), String> {
    let (book, author) = build_book(library, bytes)?;
    if let Some(shelf) = &s.shelf {
        shelf.book_opened(&book.id);
    }
    if let Some(lib) = library {
        record_open(lib, &book, &author);
    }
    s.book = Some(book);
    s.menu = false;
    s.activity = None;
    s.opened = None;
    s.open_error = None;
    Ok(())
}

fn build_book(library: Option<&Library>, bytes: Vec<u8>) -> Result<(Book, String), String> {
    let id = match library {
        Some(lib) => lib.add(&bytes).map_err(|_| UNREADABLE.to_owned())?,
        None => sha256_hex(&bytes),
    };
    let container = Epub::open(Cursor::new(bytes)).map_err(|_| NOT_EPUB.to_owned())?;
    Ok(build_from_epub(library, id, container))
}

fn build_from_epub<R: Read + Seek + 'static>(
    library: Option<&Library>,
    id: String,
    mut container: Epub<R>,
) -> (Book, String) {
    let pkg = container.package();
    let title = pkg
        .metadata
        .title
        .clone()
        .unwrap_or_else(|| "Untitled".to_owned());
    let author = pkg.metadata.creators.join(", ");
    let sizes = container.spine_sizes();
    let count = sizes.len();
    let container = Rc::new(RefCell::new(container));
    let css_cache = Rc::new(RefCell::new(HashMap::new()));
    let ch_container = Rc::clone(&container);
    let loader = ChapterLoader(Rc::new(move |idx: usize| {
        let mut epub = ch_container.borrow_mut();
        let mut css = css_cache.borrow_mut();
        let (chapter, imgs, _) = load_chapter(&mut epub, idx, Styling::Publisher, &mut css);
        let mapped = imgs
            .into_iter()
            .map(|(path, (w, h))| (path, (pixels(w), pixels(h))))
            .collect();
        Some((chapter, mapped))
    }));
    let mut book = Book::new_lazy(id, title, sizes, loader);
    book.resources = Some(Resources(Rc::new(move |path: &str| {
        container.borrow_mut().resource(path).ok()
    })));
    if let Some(saved) = library.and_then(|l| l.spot(&book.id)) {
        let last = count.saturating_sub(1);
        book.at = Spot {
            chapter: saved.chapter.min(last),
            pos: Position {
                block: saved.block,
                byte: saved.byte,
            },
        };
    }
    (book, author)
}

fn record_open(lib: &Library, book: &Book, author: &str) {
    let _meta = lib.save_meta(&BookMeta {
        id: book.id.clone(),
        title: book.title.clone(),
        author: author.to_owned(),
        opened_at: now_secs(),
        percent: book.progress_percent(),
    });
    // Not reopening it next time is the only cost of a failed write.
    let _remembered = lib.set_last(&book.id);
}

/// A URL Android or the desktop handed us, as a local path when it is one.
pub fn local_path(url: &str) -> Option<PathBuf> {
    if let Some(rest) = url.strip_prefix("file://") {
        return Some(PathBuf::from(rest));
    }
    (!url.contains("://")).then(|| PathBuf::from(url))
}

/// Fixed error codes from Kotlin (`folio-error:<code>`), not raw exception text (DoD L7).
#[must_use]
pub fn error_message(url: &str) -> Option<String> {
    match url.strip_prefix("folio-error:")? {
        "not-epub" => Some(NOT_EPUB.to_owned()),
        _ => Some(UNREADABLE.to_owned()),
    }
}

fn pixels(n: u32) -> f32 {
    f32::from(u16::try_from(n).unwrap_or(u16::MAX))
}

#[cfg(test)]
mod tests {
    use super::{NOT_EPUB, UNREADABLE, error_message, local_path, open_path};
    use folio_ui::State;
    use std::path::Path;

    // DoD L7
    #[test]
    fn error_codes_are_short_fixed_copy() {
        assert_eq!(
            error_message("folio-error:unreadable").as_deref(),
            Some(UNREADABLE)
        );
        assert_eq!(
            error_message("folio-error:not-epub").as_deref(),
            Some(NOT_EPUB)
        );
        assert!(error_message("content://media/1").is_none());
    }

    // DoD L7
    #[test]
    fn local_path_reads_file_urls_not_content() {
        assert_eq!(
            local_path("file:///data/incoming.epub").as_deref(),
            Some(Path::new("/data/incoming.epub"))
        );
        assert!(local_path("content://media/external/file/42").is_none());
        assert_eq!(
            local_path("/tmp/book.epub").as_deref(),
            Some(Path::new("/tmp/book.epub"))
        );
    }

    // DoD L7
    #[test]
    fn a_missing_file_is_unreadable_not_a_crash() {
        let mut s = State::default();
        let err =
            open_path(&mut s, None, Path::new("/nonexistent/folio-missing.epub")).unwrap_err();
        assert_eq!(err, UNREADABLE);
        assert!(s.book.is_none());
    }

    // DoD L7
    #[test]
    fn garbage_bytes_are_not_an_epub() {
        let mut s = State::default();
        let path = std::env::temp_dir().join(format!("folio-not-epub-{}.epub", std::process::id()));
        std::fs::write(&path, b"not a zip").unwrap();
        let err = open_path(&mut s, None, &path).unwrap_err();
        assert_eq!(err, NOT_EPUB);
        assert!(s.book.is_none());
        let _removed = std::fs::remove_file(path);
    }
}
