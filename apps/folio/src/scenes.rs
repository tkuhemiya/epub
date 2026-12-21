//! Fixed states of the app for snapshots and the dev window: `cargo run -p folio -- --scene dark`.
//! The `css-…` and `type-…` scenes come from the fixture book, so they need nothing downloaded.

use std::path::Path;

use folio_core::{
    Align, Face, Formatting, Look, Orientation, ParagraphStyle, Status, ThemeMode, Typography,
};
use folio_doc::Position;
use folio_ui::{Panel, Spot, State};

use crate::{S24_FE, fixture, open_path};

/// The book reading scenes open: `FOLIO_BOOK`, or a corpus book when run from the repo.
const SCENE_BOOK: &str = "corpus/se-frankenstein.epub";
/// "Letter I" in the Standard Ebooks Frankenstein: a heading, then body text.
const SCENE_CHAPTER: usize = 7;

pub type Scene = (&'static str, fn(&mut State));

pub const ALL: &[Scene] = &[
    ("light", |s| s.look.theme = ThemeMode::Light),
    ("dark", |s| s.look.theme = ThemeMode::Dark),
    ("sepia", |s| s.look.theme = ThemeMode::Sepia),
    ("night", |s| s.look.theme = ThemeMode::Night),
    ("opened", |s| {
        s.open_url("content://media/external/file/42/book.epub");
    }),
    ("library", library_scene),
    ("reading-light", |s| reading_scene(s, ThemeMode::Light, 0)),
    ("reading-dark", |s| reading_scene(s, ThemeMode::Dark, 0)),
    ("reading-sepia", |s| reading_scene(s, ThemeMode::Sepia, 0)),
    ("reading-night", |s| reading_scene(s, ThemeMode::Night, 0)),
    ("reading-page2", |s| reading_scene(s, ThemeMode::Light, 1)),
    ("reading-justified", |s| {
        s.look.typography.align = Align::Justify;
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
    // The menu and its sheets.
    ("menu", |s| {
        fixture_scene(s, "text", |_| {});
        s.menu = true;
    }),
    ("sheet-contents", |s| sheet(s, Panel::Contents)),
    ("sheet-search", |s| {
        sheet(s, Panel::Search);
        s.search.query = rune::TextEdit::new("storm");
        s.search();
    }),
    ("sheet-notes", |s| sheet(s, Panel::Notes)),
    ("sheet-text", |s| sheet(s, Panel::Text)),
    ("sheet-colours", |s| sheet(s, Panel::Colours)),
    ("sheet-light", |s| sheet(s, Panel::Light)),
    ("sheet-settings", |s| sheet(s, Panel::Settings)),
    ("bedtime", |s| {
        fixture_scene(s, "text", |_| {});
        s.prefs.light.bedtime = true;
    }),
    ("warm", |s| {
        fixture_scene(s, "text", |_| {});
        s.prefs.light.warm = true;
        s.prefs.light.warmth = 1.0;
    }),
    // Each typography requirement on the same page of text (DoD Q6).
    ("type-default", |s| fixture_scene(s, "text", |_| {})),
    ("type-small", |s| {
        fixture_scene(s, "text", |l| l.typography = l.typography.with_scale(0.8));
    }),
    ("type-large", |s| {
        fixture_scene(s, "text", |l| l.typography = l.typography.with_scale(3.0));
    }),
    ("type-tight", |s| {
        fixture_scene(s, "text", |l| {
            l.typography = l.typography.with_line_height(1.2);
        });
    }),
    ("type-loose", |s| {
        fixture_scene(s, "text", |l| {
            l.typography = l.typography.with_line_height(2.0);
        });
    }),
    ("type-spaced-letters", |s| {
        // WCAG 1.4.12: 0.12 em between letters, 0.16 em between words, 1.5 lines.
        fixture_scene(s, "text", |l| {
            l.typography = l
                .typography
                .with_letter_spacing(0.12)
                .with_word_spacing(0.16)
                .with_line_height(1.5);
        });
    }),
    ("type-justified", |s| {
        fixture_scene(s, "text", |l| l.typography.align = Align::Justify);
    }),
    ("type-paragraph-gaps", |s| {
        fixture_scene(s, "text", |l| {
            l.typography.paragraph = ParagraphStyle::Spaced(0.75);
        });
    }),
    ("type-wide-margins", |s| {
        fixture_scene(s, "text", |l| l.typography = l.typography.with_margin(0.2));
    }),
    ("type-dark", |s| {
        fixture_scene(s, "text", |l| l.theme = ThemeMode::Dark);
    }),
    ("type-scrolled", |s| {
        fixture_scene(s, "text", |l| l.scroll = true);
    }),
    // A page for each group in docs/CSS.md, then everything at once (DoD L1, L2, L3).
    ("css-box", |s| css_scene(s, "box", Formatting::Publisher)),
    ("css-text", |s| {
        css_scene(s, "css-text", Formatting::Publisher);
    }),
    ("css-fonts", |s| {
        css_scene(s, "fonts", Formatting::Publisher);
    }),
    ("css-display", |s| {
        css_scene(s, "display", Formatting::Publisher);
    }),
    ("css-floats", |s| {
        css_scene(s, "floats", Formatting::Publisher);
    }),
    ("css-breaks", |s| {
        css_scene(s, "breaks", Formatting::Publisher);
    }),
    ("css-selectors", |s| {
        css_scene(s, "selectors", Formatting::Publisher);
    }),
    ("css-tables", |s| {
        css_scene(s, "tables", Formatting::Publisher);
    }),
    ("css-svg", |s| css_scene(s, "svg", Formatting::Publisher)),
    ("css-kitchen-sink", |s| {
        css_scene(s, "kitchen-sink", Formatting::Publisher);
    }),
    ("css-kitchen-sink-mine", |s| {
        css_scene(s, "kitchen-sink", Formatting::Mine);
    }),
    ("css-broken", |s| {
        css_scene(s, "broken", Formatting::Publisher);
    }),
    ("css-broken-plain", |s| {
        css_scene(s, "broken", Formatting::Plain);
    }),
];

fn library_scene(s: &mut State) {
    s.look.theme = ThemeMode::Dark;
    let book = |id: &str, title: &str, author: &str, percent| folio_ui::LibraryBook {
        id: id.into(),
        title: title.into(),
        author: author.into(),
        percent,
        status: Status::from_percent(percent),
        collections: Vec::new(),
        ..folio_ui::LibraryBook::default()
    };
    s.library = vec![
        book(
            "alice",
            "Alice's Adventures in Wonderland",
            "Lewis Carroll",
            42,
        ),
        book("pride", "Pride and Prejudice", "Jane Austen", 0),
        book("moon", "The Moonstone", "Wilkie Collins", 100),
    ];
    s.library[0].collections.push("Childhood".into());
}

fn sheet(s: &mut State, panel: Panel) {
    fixture_scene(s, "text", |_| {});
    s.panel = Some(panel);
}

/// A page of the fixture book in the default look, changed.
fn fixture_scene(s: &mut State, page: &str, change: fn(&mut Look)) {
    let mut look = Look {
        theme: ThemeMode::Light,
        ..Look::default()
    };
    change(&mut look);
    fixture::show(s, page, look);
}

fn css_scene(s: &mut State, page: &str, formatting: Formatting) {
    let look = Look {
        theme: ThemeMode::Light,
        formatting,
        typography: Typography::default(),
        ..Look::default()
    };
    s.prefs.controls.orientation = Orientation::Free;
    fixture::show(s, page, look);
}

fn reading_scene(s: &mut State, theme: ThemeMode, turns: usize) {
    let look = Look { theme, ..s.look };
    s.look = look;
    s.prefs.look = look;
    let settings = s.page_settings(S24_FE.0, S24_FE.1, 0.0, 0.0, false);
    let path = std::env::var("FOLIO_BOOK").unwrap_or_else(|_| SCENE_BOOK.to_owned());
    if open_path(s, None, Path::new(&path)).is_ok()
        && let Some(book) = &mut s.book
    {
        let chapter = SCENE_CHAPTER.min(book.chapter_count().saturating_sub(1));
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
    s.look.theme = theme;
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
        fixed: false,
    });
}

/// The same page in one face (DoD T3, T11).
fn face_scene(s: &mut State, face: Face) {
    let mut look = Look {
        theme: ThemeMode::Light,
        ..Look::default()
    };
    look.typography.face = face;
    fixture::show(s, "text", look);
}

fn book_scene(s: &mut State, path: &str, chapter: usize) {
    s.prefs.look.theme = ThemeMode::Light;
    if open_path(s, None, Path::new(path)).is_ok()
        && let Some(book) = &mut s.book
    {
        book.at = Spot {
            chapter: chapter.min(book.chapter_count().saturating_sub(1)),
            pos: Position::default(),
        };
    }
}
