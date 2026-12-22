//! Opening books: into the library (DoD L7b), parsed, at the saved position (N4).

use std::cell::RefCell;
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Cursor, Read, Seek};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use folio_core::Look;
use folio_doc::{Position, Styling};
use folio_epub::{Epub, TocEntry};
use folio_layout::English;
use folio_library::{BookMeta, Library, Standing, load_chapter, sha256_hex};
use folio_ui::{About, Book, ChapterLoader, Heading, Resources, Shelf, Spot, State};

use crate::shelf::{LibraryShelf, now_secs};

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
    // The book is read through a shelf of its own, which can't see what this one has yet to save.
    if let Some(shelf) = &s.shelf {
        shelf.settle();
    }
    let shelf = library.map(|l| LibraryShelf::new(l.clone()));
    let id = match library {
        Some(lib) => lib.add(&bytes).map_err(|_| UNREADABLE.to_owned())?,
        None => sha256_hex(&bytes),
    };
    let container = Epub::open(Cursor::new(bytes)).map_err(|_| NOT_EPUB.to_owned())?;
    let book = build(shelf.as_ref(), id, container);
    if let Some(shelf) = &s.shelf {
        shelf.book_opened(&book.id);
    }
    if let Some(lib) = library {
        record_open(lib, &book);
    }
    s.show_book(book);
    Ok(())
}

pub fn is_epub(bytes: &[u8]) -> bool {
    Epub::open(Cursor::new(bytes)).is_ok()
}

/// Opens a book the library already has, reading only what it needs.
pub fn load_from_library(shelf: &LibraryShelf, id: &str) -> Option<Book> {
    let file = File::open(shelf.library().book_path(id)).ok()?;
    let container = Epub::open(BufReader::new(file)).ok()?;
    Some(build(Some(shelf), id.to_owned(), container))
}

/// The contents, each entry on the chapter it leads into.
fn contents(toc: Vec<TocEntry>, paths: &[String]) -> Vec<Heading> {
    toc.into_iter()
        .filter_map(|entry| {
            Some(Heading {
                chapter: paths.iter().position(|p| *p == entry.path)?,
                title: entry.title,
                depth: entry.depth,
                fragment: entry.fragment,
            })
        })
        .collect()
}

fn build<R: Read + Seek + 'static>(
    shelf: Option<&LibraryShelf>,
    id: String,
    mut container: Epub<R>,
) -> Book {
    let toc = container.toc();
    let sizes = container.spine_sizes();
    let package = container.package();
    let metadata = &package.metadata;
    let title = metadata.title.clone();
    let paths: Vec<String> = (0..package.spine_len())
        .map(|i| package.spine_item(i).map(|i| i.path.clone()))
        .map(Option::unwrap_or_default)
        .collect();
    let look: Option<Look> = shelf.and_then(|s| s.look(&id));
    // The saved place counts blocks as this styling parses them.
    let default = || shelf.and_then(Shelf::settings).map(|s| s.look);
    let formatting = look.or_else(default).unwrap_or_default().formatting;
    let about = About {
        author: metadata.creators.join(", "),
        language: English::from_tag(metadata.language.as_deref()),
        fiction: metadata.is_fiction(),
        contents: contents(toc, &paths),
        paths,
        look,
        highlights: shelf.map(|s| s.highlights(&id)).unwrap_or_default(),
    };
    let last = sizes.len().saturating_sub(1);
    let container = Rc::new(RefCell::new(container));
    let css_cache = Rc::new(RefCell::new(HashMap::new()));
    let ch_container = Rc::clone(&container);
    let loader = ChapterLoader(Rc::new(move |idx: usize, styling: Styling| {
        let mut epub = ch_container.borrow_mut();
        let mut css = css_cache.borrow_mut();
        let (chapter, imgs, _) = load_chapter(&mut epub, idx, styling, &mut css);
        let mapped = imgs
            .into_iter()
            .map(|(path, (w, h))| (path, (pixels(w), pixels(h))))
            .collect();
        Some((chapter, mapped))
    }));
    let title = title.unwrap_or_else(|| "Untitled".to_owned());
    let mut book = Book::new_lazy(id, title, sizes, loader).styled(formatting);
    book.about = about;
    book.resources = Some(Resources(Rc::new(move |path: &str| {
        container.borrow_mut().resource(path).ok()
    })));
    if let Some(saved) = shelf.and_then(|s| s.library().spot(&book.id)) {
        book.at = Spot {
            chapter: saved.chapter.min(last),
            pos: Position {
                block: saved.block,
                byte: saved.byte,
            },
        };
    }
    book
}

pub fn record_open(lib: &Library, book: &Book) {
    let _meta = lib.record_open(BookMeta {
        id: book.id.clone(),
        title: book.title.clone(),
        author: book.about.author.clone(),
        opened_at: now_secs(),
        percent: book.progress_percent(),
        standing: Standing::default(),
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
