//! Wires folio-ui into a Rune app. Android loads this as `libfolio.so`; `main.rs` runs it on desktop.

mod chrome;
mod open;

use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

use folio_core::ThemeMode;
use folio_doc::Position;
use folio_ui::{Spot, State};
use rune::{App, AppSpec};

pub use open::{library, local_path, open_bytes, open_error_message, open_path};

/// Logical size of a Galaxy S24 FE screen in dp, used for the desktop window and snapshots.
pub const S24_FE: (f32, f32) = (412.0, 892.0);

/// The book reading scenes open: `FOLIO_BOOK`, or a corpus book when run from the repo.
const SCENE_BOOK: &str = "corpus/se-frankenstein.epub";
/// "Letter I" in the Standard Ebooks Frankenstein: a heading, then body text.
const SCENE_CHAPTER: usize = 7;

pub fn spec() -> AppSpec<State> {
    AppSpec {
        scenes: &[
            ("light", |s| s.theme = ThemeMode::Light),
            ("dark", |s| s.theme = ThemeMode::Dark),
            ("sepia", |s| s.theme = ThemeMode::Sepia),
            ("oled", |s| s.theme = ThemeMode::OledBlack),
            ("opened", |s| {
                s.open_url("content://media/external/file/42/book.epub");
            }),
            ("reading-light", |s| reading_scene(s, ThemeMode::Light, 0)),
            ("reading-dark", |s| reading_scene(s, ThemeMode::Dark, 0)),
            ("reading-sepia", |s| reading_scene(s, ThemeMode::Sepia, 0)),
            ("reading-oled", |s| {
                reading_scene(s, ThemeMode::OledBlack, 0);
            }),
            ("reading-page2", |s| reading_scene(s, ThemeMode::Light, 1)),
            ("reading-images", |s| {
                // An illustrated Gutenberg edition: a plate, its caption, then text.
                book_scene(s, "corpus/pg-pride-and-prejudice.epub", 2);
            }),
            ("reading-cover", |s| {
                book_scene(s, "corpus/pg-alice.epub", 0);
            }),
            ("reading-menu", |s| {
                reading_scene(s, ThemeMode::Light, 0);
                s.menu = true;
            }),
        ],
        setup: Some(folio_ui::setup),
        ..AppSpec::new("Folio", S24_FE, init, folio_ui::view)
    }
}

/// Startup: attach the library, and open a book given on the command line (desktop).
fn init() -> State {
    chrome::clear_stale_session_at_startup();
    let mut s = State::default();
    let library = library();
    if let Some(lib) = &library {
        s.shelf = Some(Rc::new(open::LibraryShelf(lib.clone())));
    }
    let arg = rune::extra_args()
        .iter()
        .find(|a| {
            Path::new(a)
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("epub"))
        })
        .cloned();
    if let Some(path) = arg.or_else(|| std::env::var("FOLIO_OPEN").ok()) {
        let _shown_on_home = open_or_note(&mut s, &path);
    }
    s
}

fn reading_scene(s: &mut State, theme: ThemeMode, turns: usize) {
    s.theme = theme;
    let settings = s.page_settings(S24_FE.0, S24_FE.1, 0.0, 0.0);
    let path = std::env::var("FOLIO_BOOK").unwrap_or_else(|_| SCENE_BOOK.to_owned());
    if open_path(s, None, Path::new(&path)).is_ok()
        && let Some(book) = &mut s.book
    {
        let chapter = SCENE_CHAPTER.min(book.chapters.len().saturating_sub(1));
        book.at = Spot {
            chapter,
            pos: Position::default(),
        };
        if turns > 0 {
            let start = book
                .layout(chapter, &settings)
                .and_then(|l| l.pages.get(turns).map(|p| p.start));
            book.at.pos = start.unwrap_or_default();
        }
    }
}

fn book_scene(s: &mut State, path: &str, chapter: usize) {
    s.theme = ThemeMode::Light;
    if open_path(s, None, Path::new(path)).is_ok()
        && let Some(book) = &mut s.book
    {
        book.at = Spot {
            chapter: chapter.min(book.chapters.len().saturating_sub(1)),
            pos: Position::default(),
        };
    }
}

/// Opens a local book, or surfaces a readable error without dropping the current book.
fn open_or_note(s: &mut State, url: &str) -> bool {
    s.open_error = None;
    if let Some(msg) = open_error_message(url) {
        apply_open_error(s, msg);
        return false;
    }
    if let Some(path) = local_path(url) {
        let library = library();
        match open_path(s, library.as_ref(), &path) {
            Ok(()) => {
                s.opened = None;
                chrome::on_book_opened();
                true
            }
            Err(msg) => {
                let friendly =
                    if msg.contains(": No such file") || msg.contains(": Permission denied") {
                        open::MSG_UNREADABLE
                    } else {
                        open::MSG_NOT_EPUB
                    };
                apply_open_error(s, friendly);
                false
            }
        }
    } else if url.starts_with("content://") {
        s.open_url(url);
        false
    } else {
        false
    }
}

fn apply_open_error(s: &mut State, msg: &'static str) {
    s.opened = None;
    s.open_error = Some(msg.to_owned());
    if s.book.is_none() {
        chrome::on_home();
    }
}

pub fn start() {
    App::new(spec())
        .settle_ready(Duration::from_secs(5), |s: &State| {
            s.book.as_ref().is_none_or(folio_ui::Book::images_ready)
        })
        .on_open_url(|s, url, _| {
            let _shown_on_home = open_or_note(s, url);
        })
        .run();
}

rune::android_main!(start);

#[cfg(test)]
mod manifest_tests;

#[cfg(test)]
mod open_or_note_tests {
    use folio_ui::State;

    use crate::chrome;
    use crate::open::{MSG_NOT_EPUB, MSG_UNREADABLE};
    use crate::open_or_note;

    // DoD L7
    #[test]
    fn failed_open_keeps_the_book_already_on_screen() {
        let mut s = State {
            book: Some(sample_book()),
            ..State::default()
        };
        chrome::on_book_opened();
        open_or_note(&mut s, "folio-error:unreadable");
        assert!(s.book.is_some(), "must keep reading the current book");
        assert_eq!(s.open_error.as_deref(), Some(MSG_UNREADABLE));
    }

    // DoD L7
    #[test]
    fn corrupt_file_does_not_clear_an_open_book() {
        let mut s = State {
            book: Some(sample_book()),
            ..State::default()
        };
        let bad = std::env::temp_dir().join("folio-not-epub.epub");
        std::fs::write(&bad, b"not a zip").expect("write temp");
        let _failed = open_or_note(&mut s, &format!("file://{}", bad.display()));
        assert!(s.book.is_some());
        assert_eq!(s.open_error.as_deref(), Some(MSG_NOT_EPUB));
        let _removed = std::fs::remove_file(bad);
    }

    fn sample_book() -> folio_ui::Book {
        use std::collections::HashMap;

        use folio_doc::{Styling, parse_chapter};
        let xhtml = r#"<html xmlns="http://www.w3.org/1999/xhtml"><body><p>Hi</p></body></html>"#;
        let chapter = parse_chapter(xhtml, "c.xhtml", Styling::Publisher, &mut |_| None).unwrap();
        folio_ui::Book::new(
            "sample".into(),
            "Sample".into(),
            vec![chapter],
            HashMap::new(),
        )
    }
}
