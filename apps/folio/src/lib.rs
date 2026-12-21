//! Wires folio-ui into a Rune app. Android loads this as `libfolio.so`; `main.rs` runs it on desktop.

mod chrome;
mod export;
mod fixture;
mod later;
mod open;
mod scenes;
mod shelf;
#[cfg(feature = "touch-trace")]
mod trace;

use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

use folio_ui::{Shelf, State};
use rune::{App, AppSpec, Compositor, Cx, El, Frame, Tx};

pub use open::{library, local_path, open_bytes, open_path};

/// Logical size of a Galaxy S24 FE screen in dp, used for the desktop window and snapshots.
pub const S24_FE: (f32, f32) = (412.0, 892.0);

pub fn spec() -> AppSpec<State> {
    AppSpec {
        scenes: scenes::ALL,
        fonts: folio_ui::FONTS,
        families: folio_ui::FAMILIES,
        setup: Some(folio_ui::setup),
        ..AppSpec::new("Folio", S24_FE, init, view)
    }
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    chrome::follow(s);
    folio_ui::view(s, cx)
}

/// Startup: attach the library, and open a book given on the command line (desktop).
fn init() -> State {
    let mut s = State::default();
    let library = library();
    if let Some(lib) = &library {
        let shelf = Rc::new(shelf::LibraryShelf::new(lib.clone()));
        s.shelf = Some(shelf.clone());
        // Snapshots pick their own look; leftover settings must not tint them.
        if !rune::is_headless() {
            s.load_fonts();
            if let Some(prefs) = shelf.settings() {
                s.apply_prefs(prefs);
            }
        }
        s.refresh_library();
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
    } else if !rune::is_headless()
        && let Some(lib) = &library
        && let Some(id) = lib.last()
    {
        // Opening the app goes straight back into the last book, at its saved page. Snapshots
        // and scripted runs skip this so they never show the user's own library.
        let _home_instead = open_path(&mut s, Some(lib), &lib.book_path(&id));
    }
    chrome::follow(&s);
    s
}

/// Something Android passed on that isn't a book: a volume key (DoD I2), or a no.
fn told(s: &mut State, what: &str, tx: &mut Tx) {
    let up_is_forward = s.prefs.controls.volume_inverted;
    match what {
        "volume-up" => s.turn_by_key(up_is_forward, tx),
        "volume-down" => s.turn_by_key(!up_is_forward, tx),
        "quiet-refused" => {
            s.prefs.quiet.on = false;
            s.open_error = Some(
                "To silence notifications, allow Folio under Do Not Disturb access.".to_owned(),
            );
        }
        "no-dictionary" => {
            s.open_error = Some("No app on this phone looks words up.".to_owned());
        }
        _ => {}
    }
}

/// Opens a local book, or surfaces a short wrapping error without dropping the current book.
fn open_or_note(s: &mut State, url: &str) -> bool {
    if let Some(msg) = open::error_message(url) {
        apply_open_error(s, msg);
        return false;
    }
    if let Some(path) = local_path(url) {
        let library = library();
        match open_path(s, library.as_ref(), &path) {
            Ok(()) => true,
            Err(msg) => {
                apply_open_error(s, msg);
                false
            }
        }
    } else {
        // content:// is copied by FolioActivity; anything else is shown on home.
        s.open_url(url);
        false
    }
}

fn apply_open_error(s: &mut State, msg: String) {
    s.opened = None;
    s.open_error = Some(msg);
}

/// Draws every frame whole. Rune redraws only what changed, and scrolls by copying what it already
/// drew; on the Galaxy A12 (`PowerVR` GE8320, Vulkan) the copy never lands, so a scrolled list kept
/// showing its old rows. Rune drops both shortcuts for an app that composes its own frames.
struct WholeFrames;

impl Compositor<State> for WholeFrames {
    fn render(&mut self, frame: &mut Frame<'_, State>) {
        frame.draw_ui();
    }

    /// Nothing here but the UI, so a frame that would look the same is still never drawn (Q1).
    fn draws_own(&self) -> bool {
        false
    }
}

pub fn start() {
    let mut app = App::new(spec());
    if cfg!(target_os = "android") {
        app = app.compositor(WholeFrames);
    }
    #[cfg(feature = "touch-trace")]
    {
        app = trace::touches(app);
    }
    app.settle_ready(Duration::from_secs(5), |s: &State| {
        s.book.as_ref().is_none_or(folio_ui::Book::images_ready)
    })
    .on_open_url(|s, url, tx| match url.strip_prefix("folio:") {
        Some(what) => told(s, what, tx),
        None => {
            let _shown_on_home = open_or_note(s, url);
        }
    })
    .run();
}

rune::android_main!(start);

#[cfg(test)]
mod manifest_tests;

#[cfg(test)]
mod open_or_note_tests {
    use folio_ui::State;

    use super::open_or_note;
    use crate::open::{NOT_EPUB, UNREADABLE};

    // DoD L7
    #[test]
    fn failed_open_keeps_the_book_already_on_screen() {
        let mut s = State {
            book: Some(sample_book()),
            ..State::default()
        };
        open_or_note(&mut s, "folio-error:unreadable");
        assert!(s.book.is_some(), "must keep reading the current book");
        assert_eq!(s.open_error.as_deref(), Some(UNREADABLE));
    }

    // DoD L7
    #[test]
    fn a_bad_file_does_not_clear_an_open_book() {
        let mut s = State {
            book: Some(sample_book()),
            ..State::default()
        };
        let bad = std::env::temp_dir().join(format!("folio-not-epub-{}.epub", std::process::id()));
        std::fs::write(&bad, b"not a zip").unwrap();
        let _failed = open_or_note(&mut s, &format!("file://{}", bad.display()));
        assert!(s.book.is_some());
        assert_eq!(s.open_error.as_deref(), Some(NOT_EPUB));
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
