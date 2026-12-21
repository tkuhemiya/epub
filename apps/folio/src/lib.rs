//! Wires folio-ui into a Rune app. Android loads this as `libfolio.so`; `main.rs` runs it on desktop.

mod open;

use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

use folio_core::{Align, Face, ThemeMode};
use folio_doc::Position;
use folio_ui::{Shelf, Spot, State};
use rune::{App, AppSpec};

pub use open::{library, local_path, open_bytes, open_path};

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
            ("night", |s| s.theme = ThemeMode::Night),
            ("opened", |s| {
                s.open_url("content://media/external/file/42/book.epub");
            }),
            ("reading-light", |s| reading_scene(s, ThemeMode::Light, 0)),
            ("reading-dark", |s| reading_scene(s, ThemeMode::Dark, 0)),
            ("reading-sepia", |s| reading_scene(s, ThemeMode::Sepia, 0)),
            ("reading-night", |s| reading_scene(s, ThemeMode::Night, 0)),
            ("reading-page2", |s| reading_scene(s, ThemeMode::Light, 1)),
            ("reading-justified", |s| {
                s.typography.align = Align::Justify;
                reading_scene(s, ThemeMode::Light, 0);
            }),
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
            ("reading-menu-night", |s| {
                reading_scene(s, ThemeMode::Night, 0);
                s.menu = true;
            }),
            ("activity", |s| activity_scene(s, ThemeMode::Light)),
            ("activity-dark", |s| activity_scene(s, ThemeMode::Dark)),
            ("activity-night", |s| activity_scene(s, ThemeMode::Night)),
            ("face-literata", |s| face_scene(s, Face::Literata)),
            ("face-source-serif", |s| face_scene(s, Face::SourceSerif)),
            ("face-garamond", |s| face_scene(s, Face::Garamond)),
            ("face-source-sans", |s| face_scene(s, Face::SourceSans)),
            ("face-inter", |s| face_scene(s, Face::Inter)),
            ("face-atkinson", |s| face_scene(s, Face::Atkinson)),
        ],
        fonts: folio_ui::FONTS,
        families: folio_ui::FAMILIES,
        setup: Some(folio_ui::setup),
        ..AppSpec::new("Folio", S24_FE, init, folio_ui::view)
    }
}

/// Startup: attach the library, and open a book given on the command line (desktop).
fn init() -> State {
    let mut s = State::default();
    let library = library();
    if let Some(lib) = &library {
        let shelf = open::LibraryShelf::new(lib.clone());
        // Snapshots pick their own theme and face; a leftover prefs file must not tint them.
        if !rune::is_headless()
            && let Some((theme, typography)) = shelf.prefs()
        {
            s.apply_prefs(theme, typography);
        }
        s.shelf = Some(Rc::new(shelf));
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
    s
}

fn reading_scene(s: &mut State, theme: ThemeMode, turns: usize) {
    s.theme = theme;
    let settings = s.page_settings(S24_FE.0, S24_FE.1, 0.0, 0.0, false);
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

/// The activity screen over a made-up year of reading, the same on every run (DoD P1).
fn activity_scene(s: &mut State, theme: ThemeMode) {
    use folio_core::{History, PageRead};
    s.theme = theme;
    // 2026-12-21. Reading most evenings, more at weekends, a two-week gap in spring.
    let today = 20_808;
    let mut reads = Vec::new();
    let mut seed: u32 = 7;
    for day in (today - 364)..=today {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        let roll = (seed >> 16) % 100;
        let gap = (today - 270..today - 256).contains(&day);
        if gap || roll < 22 {
            continue;
        }
        let weekend = matches!(folio_core::weekday(day), 0 | 6);
        let pages = 4 + roll % 18 + if weekend { 14 } else { 0 };
        for p in 0..pages {
            reads.push(PageRead {
                at: day * 86_400 + 19 * 3600 + i64::from(p) * 90,
                offset: 0,
                dwell_secs: 70 + (roll % 5) * 10,
                words: 260,
                book: "frankenstein".into(),
                title: if day % 40 < 20 {
                    "Frankenstein"
                } else {
                    "Middlemarch"
                }
                .into(),
            });
        }
    }
    s.activity = Some(folio_ui::Activity {
        history: History::new(&reads, today),
        selected: Some(today - 2),
    });
}

/// The reading scene in one face (DoD T3, T11).
fn face_scene(s: &mut State, face: Face) {
    s.typography.face = face;
    reading_scene(s, ThemeMode::Light, 0);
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

/// Opens a local book, or remembers the URL so the home screen can say what was asked for.
fn open_or_note(s: &mut State, url: &str) -> bool {
    if let Some(path) = local_path(url) {
        let library = library();
        open_path(s, library.as_ref(), &path).is_ok()
    } else {
        // content:// needs the Android document bridge (with the environment setup).
        s.open_url(url);
        false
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
