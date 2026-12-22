use std::path::PathBuf;

use folio_core::{Highlight, Marker, ThemeMode};
use folio_library::{Library, LoggedFriction, LoggedPage};
use folio_ui::{Export, Import, PageSeen, Shelf, Spot, State};

use super::{highlights_from_json, highlights_to_json, log_to_csv, log_to_json, restore};
use crate::shelf::LibraryShelf;
use crate::{fixture, open_bytes};

/// A library in a folder of its own, gone when the test is.
struct Temp(PathBuf);

impl Temp {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("folio-{name}-{}", std::process::id()));
        let _cleared = std::fs::remove_dir_all(&dir);
        Self(dir)
    }

    fn library(&self) -> Library {
        Library::new(&self.0)
    }

    fn shelf(&self) -> std::rc::Rc<LibraryShelf> {
        std::rc::Rc::new(LibraryShelf::new(self.library()))
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _cleared = std::fs::remove_dir_all(&self.0);
    }
}

fn highlight(chapter: usize, byte: usize, note: &str) -> Highlight {
    let item = (chapter + 1) * 2;
    Highlight {
        start: format!("epubcfi(/6/{item}!/4/4/1:{byte})"),
        end: format!("epubcfi(/6/{item}!/4/4/1:{})", byte + 9),
        chapter,
        chapter_title: "A “quoted” title".into(),
        text: "two\nlines".into(),
        note: note.into(),
        marker: Marker::Pink,
        at: 1_790_000_000,
    }
}

fn page(at: i64, title: &str, size: &str) -> LoggedPage {
    LoggedPage {
        at,
        offset: 19_800,
        dwell_secs: 41,
        words: 250,
        book: "abc".into(),
        title: title.into(),
        chapter: 3,
        settings: vec![("size".into(), size.into())],
    }
}

// DoD H3: what comes back from the JSON is what went in.
#[test]
fn highlights_survive_json() {
    let all = [highlight(0, 4, ""), highlight(2, 9, "Why \"this\"?")];
    let text = highlights_to_json("id", "Title", "Author", &all);
    let (about, back) = highlights_from_json(&text).unwrap();
    assert_eq!((about.id.as_str(), about.title.as_str()), ("id", "Title"));
    assert_eq!(back, all);
    assert!(highlights_from_json("{}").is_err());
    assert!(highlights_from_json("not json").is_err());
}

fn open_fixture(temp: &Temp) -> State {
    let mut s = State {
        shelf: Some(temp.shelf()),
        ..State::default()
    };
    open_bytes(&mut s, Some(&temp.library()), fixture::epub().unwrap()).unwrap();
    s
}

// DoD H3: exported from one install, imported into another, on the same words.
#[test]
fn highlights_move_between_installs() {
    let (from, to) = (Temp::new("marks-from"), Temp::new("marks-to"));
    let mut a = open_fixture(&from);
    let shelf = from.shelf();
    let mine = [highlight(1, 0, ""), highlight(0, 7, "Early")];
    a.book.as_mut().unwrap().about.highlights = mine.to_vec();
    let mut file = Vec::new();
    shelf
        .export(Export::HighlightsJson, a.book.as_ref(), &mut file)
        .unwrap();
    let mut b = open_fixture(&to);
    b.import(Import::Highlights, "marks.json", &mut file.as_slice());
    b.import(Import::Highlights, "marks.json", &mut file.as_slice());
    let got = b.book.as_ref().unwrap().about.highlights.clone();
    assert_eq!(
        got,
        [mine[1].clone(), mine[0].clone()],
        "in reading order, once"
    );
    // And they are there when the book is opened again.
    let again = open_fixture(&to);
    assert_eq!(again.book.unwrap().about.highlights, got);
}

// DoD R6: a spreadsheet gets a column per setting, and titles can't break or run in it.
#[test]
fn the_log_exports_as_csv() {
    let friction = LoggedFriction {
        at: 15,
        offset: 0,
        kind: "undo".into(),
        book: "abc".into(),
    };
    let pages = [page(10, "Who, \"me\"?", "1.00"), page(20, "=1+1", "1.20")];
    let csv = log_to_csv(&pages, &[friction]);
    let rows: Vec<&str> = csv.split("\r\n").collect();
    assert_eq!(rows[0], "kind,time,book,title,chapter,seconds,words,size");
    assert_eq!(
        rows[1],
        "page,1970-01-01T05:30:10+05:30,abc,\"Who, \"\"me\"\"?\",4,41,250,1.00"
    );
    assert_eq!(rows[2], "undo,1970-01-01T00:00:15+00:00,abc,,,,,");
    assert!(rows[3].contains(",'=1+1,") && rows[3].ends_with(",1.20"));
}

#[test]
fn the_log_exports_as_json() {
    let text = log_to_json(&[page(10, "T", "1.00")], &[]);
    let file: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(file["pages"][0]["settings"]["size"], "1.00");
    assert_eq!(file["pages"][0]["words"], 250);
}

// DoD L10: book, place, look, settings, highlights, status and chart, onto a fresh install.
#[test]
fn a_backup_brings_everything_back() {
    let (old, new) = (Temp::new("backup-old"), Temp::new("backup-new"));
    let mut s = open_fixture(&old);
    let id = s.book.as_ref().unwrap().id.clone();
    s.set_theme(ThemeMode::Night);
    s.adjust(|p| p.controls.mirrored = true);
    // Closing finishes its saves; another shelf wouldn't wait for them.
    drop(s);
    let shelf = old.shelf();
    shelf.save_highlights(&id, &[highlight(0, 4, "Kept")]);
    shelf.save_collections(&id, &["Gothic".to_owned()]);
    let spot = Spot {
        chapter: 1,
        ..Spot::default()
    };
    shelf.save_spot(&id, spot);
    shelf.library().log_page(&page(10, "T", "1.00")).unwrap();
    let mut file = Vec::new();
    shelf.export(Export::Backup, None, &mut file).unwrap();

    let mut fresh = State {
        shelf: Some(new.shelf()),
        ..State::default()
    };
    fresh.import(Import::Backup, "backup.zip", &mut file.as_slice());
    assert_eq!(fresh.open_error.as_deref(), Some("Restored, with 1 book."));
    assert!(fresh.prefs.controls.mirrored);
    assert_eq!(fresh.library[0].collections, ["Gothic"]);
    fresh.open_library_book(&id);
    let book = fresh.book.as_ref().unwrap();
    assert_eq!(book.at, spot);
    assert_eq!(book.about.highlights[0].note, "Kept");
    assert_eq!(fresh.look.theme, ThemeMode::Night);
    assert_eq!(new.shelf().history(), shelf.history());
    assert_eq!(
        std::fs::read_dir(&new.0)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name() == "restoring.zip")
            .count(),
        0
    );
}

// The wrong file changes nothing.
#[test]
fn only_a_backup_restores() {
    let temp = Temp::new("not-a-backup");
    let library = temp.library();
    library.save_prefs("theme=sepia\n").unwrap();
    let epub = fixture::epub().unwrap();
    for bytes in [b"nonsense".as_slice(), epub.as_slice()] {
        assert!(restore(&library, &mut &bytes[..]).is_err());
    }
    assert_eq!(library.prefs().as_deref(), Some("theme=sepia\n"));
    assert_eq!(library.ids().len(), 0);
}

// DoD R2, R6: pages go in with their settings, and deleting leaves no rows.
#[test]
fn a_page_read_is_logged_and_can_be_deleted() {
    let temp = Temp::new("page-read");
    let shelf = temp.shelf();
    shelf.book_opened("abc");
    shelf.page_read(&PageSeen {
        book: "abc".into(),
        title: "T".into(),
        chapter: 1,
        words: 200,
        settings: vec![("face", "inter".into())],
    });
    let log = shelf.library().reading_log();
    assert_eq!(log[0].settings, [("face".to_owned(), "inter".to_owned())]);
    shelf.delete_log();
    assert_eq!(shelf.library().reading_log(), []);
}

// DoD L8, L7b: books added without opening them have their title, author and cover.
#[test]
fn added_books_show_with_their_covers() {
    let temp = Temp::new("added");
    let mut s = State {
        shelf: Some(temp.shelf()),
        ..State::default()
    };
    s.import(
        Import::Books,
        "x.epub",
        &mut fixture::epub().unwrap().as_slice(),
    );
    s.import(Import::Books, "y.epub", &mut b"nope".as_slice());
    assert_eq!(s.library.len(), 1);
    assert_eq!(s.library[0].author, "Edward Bulwer-Lytton");
    let cover = temp.shelf().cover(&s.library[0].id).unwrap();
    assert!(cover.starts_with(b"<svg"));
}

// DoD T11: an imported font is kept, and settings find it again after a relaunch.
#[test]
fn an_imported_font_is_there_after_a_relaunch() {
    let temp = Temp::new("font");
    let mut s = open_fixture(&temp);
    let font = std::fs::read("fixtures/css/fixture-font.ttf").unwrap();
    s.import(Import::Font, "mine.ttf", &mut font.as_slice());
    assert_eq!(s.open_error.as_deref(), Some("Reading in Folio Fixture."));
    s.use_for_all();
    drop(s);
    let mut again = State {
        shelf: Some(temp.shelf()),
        ..State::default()
    };
    again.load_fonts();
    again.apply_prefs(temp.shelf().settings().unwrap());
    assert_eq!(again.look.typography.face.family(), "Folio Fixture");
    again.import(Import::Font, "bad.ttf", &mut b"nope".as_slice());
    assert_eq!(again.fonts.len(), 1);
}
