//! Opening books: into the library (DoD L7b), parsed, at the saved position (N4).

use std::cell::RefCell;
use std::collections::HashMap;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use folio_doc::{Position, Styling};
use folio_epub::Epub;
use folio_library::{Library, SavedSpot, sha256_hex};
use folio_ui::{Book, Resources, Shelf, Spot, State};

/// Android-style application id, which names the data directory on desktop.
const APP_ID: &str = "dev.folio.reader";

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
        // A failed save keeps the previous position; nothing useful to show mid-page.
        let _kept_previous = self.0.save_spot(book, saved);
        crate::chrome::touch_turn();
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
    s.book = Some(book);
    s.menu = false;
    Ok(())
}

/// A URL Android or the desktop handed us, as a local path when it is one.
pub fn local_path(url: &str) -> Option<PathBuf> {
    if let Some(rest) = url.strip_prefix("file://") {
        let path = PathBuf::from(rest);
        return path.exists().then_some(path);
    }
    let path = PathBuf::from(url);
    (!url.contains("://") && path.exists()).then_some(path)
}

/// Error URIs forwarded from Kotlin when `content://` open fails (DoD L7).
pub fn open_error(url: &str) -> Option<String> {
    url.strip_prefix("folio-error:").map(decode_error_message)
}

fn decode_error_message(encoded: &str) -> String {
    let mut out = String::with_capacity(encoded.len());
    let bytes = encoded.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = &encoded[i + 1..i + 3];
            if let Ok(byte) = u8::from_str_radix(hex, 16) {
                out.push(char::from(byte));
                i += 3;
                continue;
            }
        }
        out.push(char::from(bytes[i]));
        i += 1;
    }
    out
}

fn pixels(n: u32) -> f32 {
    f32::from(u16::try_from(n).unwrap_or(u16::MAX))
}

#[cfg(test)]
mod tests {
    use super::{decode_error_message, local_path, open_error};
    use std::path::Path;

    // DoD L7
    #[test]
    fn open_error_decodes_folio_error_scheme() {
        let msg = open_error("folio-error:Could%20not%20read").expect("error uri");
        assert_eq!(msg, "Could not read");
        assert!(open_error("content://x").is_none());
    }

    // DoD L7
    #[test]
    fn local_path_accepts_existing_file_urls() {
        let here = Path::new(env!("CARGO_MANIFEST_DIR")).join("AndroidManifest.xml");
        let url = format!("file://{}", here.display());
        assert_eq!(local_path(&url).as_deref(), Some(here.as_path()));
        assert!(local_path("content://media/external/file/1").is_none());
    }

    #[test]
    fn decode_error_message_handles_plain_text() {
        assert_eq!(decode_error_message("bad-epub"), "bad-epub");
    }
}
