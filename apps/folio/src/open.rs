//! Opening books: into the library (DoD L7b), parsed, at the saved position (N4).

use std::cell::RefCell;
use std::collections::HashMap;
use std::io::{self, Cursor};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use folio_doc::{Position, Styling};
use folio_epub::Epub;
use folio_library::{Library, SavedSpot, sha256_hex};
use folio_ui::{Book, Resources, Shelf, Spot, State};

/// Must match Kotlin `INCOMING_EPUB_FILE_NAME` in `ContentOpenOutcome.kt`.
pub const INCOMING_EPUB_NAME: &str = "incoming.epub";

/// Android-style application id, which names the data directory on desktop.
const APP_ID: &str = "dev.folio.reader";

/// User-visible copy for Kotlin error codes (DoD L7).
pub const MSG_UNREADABLE: &str = "That file could not be read. Try another copy of the book.";
pub const MSG_NOT_EPUB: &str = "That file is not a readable EPUB.";

/// Why [`open_path`] failed.
#[derive(Debug)]
pub enum OpenError {
    Unreadable(io::Error),
    NotEpub(String),
}

impl OpenError {
    #[must_use]
    pub fn user_message(&self) -> &'static str {
        match self {
            Self::Unreadable(_) => MSG_UNREADABLE,
            Self::NotEpub(_) => MSG_NOT_EPUB,
        }
    }
}

/// The library in the app's data directory.
pub fn library() -> Option<Library> {
    rune::dirs::AppDirs::new(APP_ID).map(|d| Library::new(d.data().join("library")))
}

/// Saves positions into the library on every page turn.
#[derive(Debug)]
pub struct LibraryShelf(pub Library);

impl Shelf for LibraryShelf {
    fn save_spot(&self, book: &str, spot: Spot) {
        let saved = SavedSpot {
            chapter: spot.chapter,
            block: spot.pos.block,
            byte: spot.pos.byte,
        };
        let _kept_previous = self.0.save_spot(book, saved);
    }
}

/// Opens a book from a local path. `library` is None for scenes and snapshots, which must not
/// write to the user's library.
///
/// # Errors
/// [`OpenError::Unreadable`] or [`OpenError::NotEpub`].
pub fn open_path(s: &mut State, library: Option<&Library>, path: &Path) -> Result<(), OpenError> {
    let bytes = std::fs::read(path).map_err(OpenError::Unreadable)?;
    let result = open_bytes(s, library, bytes);
    if result.is_ok() && is_incoming_staging(path) {
        let _removed = std::fs::remove_file(path);
    }
    result
}

/// Opens a book from its bytes: adds it to the library (deduplicated by content hash), parses
/// it, and restores the saved position.
///
/// # Errors
/// When the bytes aren't a readable EPUB, or the library copy can't be written.
pub fn open_bytes(
    s: &mut State,
    library: Option<&Library>,
    bytes: Vec<u8>,
) -> Result<(), OpenError> {
    let id = match library {
        Some(lib) => lib
            .add(&bytes)
            .map_err(|e| OpenError::NotEpub(format!("{e}")))?,
        None => sha256_hex(&bytes),
    };
    let container =
        Epub::open(Cursor::new(bytes.clone())).map_err(|e| OpenError::NotEpub(format!("{e}")))?;
    let loaded = folio_library::load(bytes, Styling::Publisher).map_err(OpenError::NotEpub)?;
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

/// Fixed error codes from Kotlin (`folio-error:<code>`), not raw exception text (DoD L7).
#[must_use]
pub fn open_error_message(url: &str) -> Option<&'static str> {
    let code = url.strip_prefix("folio-error:")?;
    if code == "not-epub" {
        Some(MSG_NOT_EPUB)
    } else {
        Some(MSG_UNREADABLE)
    }
}

fn is_incoming_staging(path: &Path) -> bool {
    path.file_name().is_some_and(|n| n == INCOMING_EPUB_NAME)
}

fn pixels(n: u32) -> f32 {
    f32::from(u16::try_from(n).unwrap_or(u16::MAX))
}

#[cfg(test)]
mod tests {
    use super::{OpenError, local_path, open_error_message, open_path};
    use folio_ui::State;
    use std::path::Path;

    // DoD L7
    #[test]
    fn open_error_maps_fixed_codes() {
        assert_eq!(
            open_error_message("folio-error:unreadable"),
            Some(super::MSG_UNREADABLE)
        );
        assert_eq!(
            open_error_message("folio-error:not-epub"),
            Some(super::MSG_NOT_EPUB)
        );
        assert!(open_error_message("content://x").is_none());
    }

    // DoD L7
    #[test]
    fn local_path_parses_without_existence_check() {
        assert_eq!(
            local_path("file:///data/incoming.epub").as_deref(),
            Some(Path::new("/data/incoming.epub"))
        );
        assert!(local_path("content://media/1").is_none());
    }

    // DoD L7
    #[test]
    fn missing_file_surfaces_unreadable_error() {
        let mut s = State::default();
        let missing = Path::new("/nonexistent/folio-test-missing.epub");
        let err = open_path(&mut s, None, missing).expect_err("missing file");
        assert!(matches!(err, OpenError::Unreadable(_)));
    }
}
