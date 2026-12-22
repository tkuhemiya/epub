//! The shelf the UI asks for things, over the library on disk.

use std::cell::RefCell;
use std::io::{self, Read, Write};
use std::time::{SystemTime, UNIX_EPOCH};

use folio_core::{
    Face, Friction, Highlight, History, Look, PageRead, Settings, Status, local_day, pace,
};
use folio_library::{Library, LoggedFriction, LoggedPage, SavedSpot};
use folio_ui::{Book, Export, Import, LibraryBook, PageSeen, Shelf, Spot};

use crate::later::Later;
use crate::{chrome, export, open};

/// Saves positions into the library on every page turn, and logs each page read (DoD R1).
#[derive(Debug)]
pub struct LibraryShelf {
    later: Later,
    /// The book on screen and when its current page appeared (unix seconds).
    shown: RefCell<Option<(String, i64)>>,
}

impl LibraryShelf {
    pub fn new(library: Library) -> Self {
        Self {
            later: Later::new(library),
            shown: RefCell::new(None),
        }
    }

    /// The library, with everything saved so far in it.
    pub fn library(&self) -> &Library {
        self.later.library()
    }

    /// The log as reads, for the chart and the reader's pace.
    fn reads(&self) -> Vec<PageRead> {
        let read = |p: LoggedPage| PageRead {
            at: p.at,
            offset: p.offset,
            dwell_secs: p.dwell_secs,
            words: p.words,
            book: p.book,
            title: p.title,
        };
        self.library().reading_log().into_iter().map(read).collect()
    }

    /// Finds an imported font by the id settings name it with.
    fn face(&self) -> impl Fn(&str) -> Option<Face> + use<> {
        let fonts: Vec<_> = self
            .library()
            .fonts()
            .iter()
            .filter_map(|(id, bytes)| folio_ui::import_face(id, bytes))
            .collect();
        move |id| {
            let found = fonts.iter().find(|f| f.id == id);
            found.map(|f| Face::Imported(*f))
        }
    }

    pub fn highlights(&self, id: &str) -> Vec<Highlight> {
        let text = self.library().highlights(id);
        text.and_then(|t| export::highlights_from_json(&t).ok())
            .map(|(_, highlights)| highlights)
            .unwrap_or_default()
    }

    /// A book's own look, over the default for what its file leaves out.
    pub fn look(&self, id: &str) -> Option<Look> {
        let text = self.library().look(id)?;
        Some(Look::from_text(&text, Look::default(), &self.face()))
    }

    fn import_books(&self, bytes: &[u8]) -> Result<String, String> {
        if !open::is_epub(bytes) {
            return Err(open::NOT_EPUB.to_owned());
        }
        let id = self.library().add(bytes);
        let id = id.map_err(|_| "That book could not be copied in.".to_owned())?;
        self.library().record_added(&id);
        let title = self.library().meta(&id).map(|m| m.title);
        Ok(format!("Added {}.", title.unwrap_or_default()))
    }
}

pub fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0))
}

/// The phone's offset from UTC at `secs`, daylight saving included.
fn offset_at(secs: i64) -> i32 {
    rune::LocalTime::at(secs.saturating_mul(1000)).offset
}

fn read_all(file: &mut dyn Read) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)
        .map_err(|_| open::UNREADABLE.to_owned())?;
    Ok(bytes)
}

impl Shelf for LibraryShelf {
    fn save_spot(&self, book: &str, spot: Spot) {
        let saved = SavedSpot {
            chapter: spot.chapter,
            block: spot.pos.block,
            byte: spot.pos.byte,
        };
        let book = book.to_owned();
        self.later.write(move |library| {
            // A failed save keeps the previous position; nothing useful to show mid-page.
            let _kept_previous = library.save_spot(&book, saved);
        });
    }

    fn settle(&self) {
        self.library();
    }

    fn book_opened(&self, book: &str) {
        *self.shown.borrow_mut() = Some((book.to_owned(), now_secs()));
    }

    fn page_read(&self, page: &PageSeen) {
        chrome::page_turn();
        let now = now_secs();
        let shown = self.shown.replace(Some((page.book.clone(), now)));
        // Time is only known from when this book's page appeared.
        let Some((_, since)) = shown.filter(|(b, _)| *b == page.book) else {
            return;
        };
        let mut settings: Vec<(String, String)> = page
            .settings
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect();
        // R2: how bright the room was, where there is a sensor.
        if let Some(lux) = chrome::ambient_light() {
            settings.push(("ambient-light".to_owned(), lux));
        }
        let logged = LoggedPage {
            at: since,
            offset: offset_at(since),
            dwell_secs: u32::try_from((now - since).max(0)).unwrap_or(u32::MAX),
            words: page.words,
            book: page.book.clone(),
            title: page.title.clone(),
            chapter: u32::try_from(page.chapter).unwrap_or(u32::MAX),
            settings,
        };
        self.later.write(move |library| {
            // A page that fails to log is lost from the chart; reading goes on.
            let _logged = library.log_page(&logged);
        });
    }

    fn friction(&self, book: &str, what: Friction) {
        let at = now_secs();
        let logged = LoggedFriction {
            at,
            offset: offset_at(at),
            kind: what.id().to_owned(),
            book: book.to_owned(),
        };
        self.later.write(move |library| {
            let _logged = library.log_friction(&logged);
        });
    }

    fn history(&self) -> Option<History> {
        let now = now_secs();
        Some(History::new(&self.reads(), local_day(now, offset_at(now))))
    }

    fn words_per_minute(&self, book: &str, fiction: bool) -> f32 {
        pace::words_per_minute(&self.reads(), book, fiction)
    }

    fn save_settings(&self, settings: &Settings) {
        let text = settings.to_text();
        self.later.write(move |library| {
            // A failed write keeps the last saved settings; this session already has the pick.
            let _kept_previous = library.save_prefs(&text);
        });
    }

    fn settings(&self) -> Option<Settings> {
        let text = self.library().prefs()?;
        Some(Settings::from_text(&text, &self.face()))
    }

    fn save_look(&self, book: &str, look: Option<&Look>) {
        let text = look.map(Look::to_text);
        let book = book.to_owned();
        self.later.write(move |library| {
            let _kept_previous = library.save_look(&book, text.as_deref());
        });
    }

    fn library_books(&self) -> Vec<LibraryBook> {
        let entry = |m: folio_library::BookMeta| {
            let status = m.standing.status.as_deref().and_then(Status::from_id);
            LibraryBook {
                status: status.unwrap_or_else(|| Status::from_percent(m.percent)),
                collections: m.standing.collections,
                opened_at: m.opened_at,
                id: m.id,
                title: m.title,
                author: m.author,
                percent: m.percent,
            }
        };
        self.library().entries().into_iter().map(entry).collect()
    }

    fn load_book(&self, id: &str) -> Option<Book> {
        let book = open::load_from_library(self, id)?;
        open::record_open(self.library(), &book);
        self.book_opened(&book.id);
        Some(book)
    }

    fn cover(&self, id: &str) -> Option<Vec<u8>> {
        self.library().cover(id)
    }

    fn save_progress(&self, book: &str, percent: u8) {
        let book = book.to_owned();
        self.later.write(move |library| {
            let _saved = library.save_percent(&book, percent);
        });
    }

    fn save_status(&self, book: &str, status: Status) {
        let set = |s: &mut folio_library::Standing| s.status = Some(status.id().to_owned());
        let _saved = self.library().set_standing(book, set);
    }

    fn save_collections(&self, book: &str, collections: &[String]) {
        let set = |s: &mut folio_library::Standing| s.collections = collections.to_vec();
        let _saved = self.library().set_standing(book, set);
    }

    fn save_highlights(&self, book: &str, highlights: &[Highlight]) {
        let title = self.library().meta(book).map(|m| (m.title, m.author));
        let (title, author) = title.unwrap_or_default();
        let text = export::highlights_to_json(book, &title, &author, highlights);
        let text = (!highlights.is_empty()).then_some(text);
        let _kept_previous = self.library().save_highlights(book, text.as_deref());
    }

    fn export_name(&self, what: Export, book: Option<&Book>) -> Result<String, String> {
        export::name(what, book)
    }

    fn export(&self, what: Export, book: Option<&Book>, out: &mut dyn Write) -> io::Result<()> {
        export::write(self.library(), what, book, out)
    }

    fn import(
        &self,
        what: Import,
        name: &str,
        file: &mut dyn Read,
        book: Option<&mut Book>,
    ) -> Result<String, String> {
        match what {
            Import::Books => self.import_books(&read_all(file)?),
            Import::Backup => export::restore(self.library(), file),
            Import::Highlights => {
                let book = book.ok_or("Open the book those highlights are for first.")?;
                let text = String::from_utf8(read_all(file)?);
                let text = text.map_err(|_| export::NOT_HIGHLIGHTS.to_owned())?;
                let count = export::merge_highlights(book, &text)?;
                self.save_highlights(&book.id, &book.about.highlights);
                Ok(format!("Added {count} highlights from {name}."))
            }
            // The UI registers a font before it is kept, through `save_font`.
            Import::Font => Err("That font could not be read.".to_owned()),
        }
    }

    fn save_font(&self, bytes: &[u8]) -> Result<String, String> {
        let id = self.library().add_font(bytes);
        id.map_err(|_| "That font could not be kept.".to_owned())
    }

    fn fonts(&self) -> Vec<(String, Vec<u8>)> {
        self.library().fonts()
    }

    fn delete_log(&self) {
        let _deleted = self.library().delete_log();
    }

    fn time_zone(&self) -> Option<String> {
        chrome::time_zone()
    }

    fn look_up(&self, word: &str) {
        chrome::look_up(word);
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;
    use std::time::Duration;

    use folio_library::{Library, SavedSpot};
    use folio_ui::State;

    use super::LibraryShelf;
    use crate::{fixture, open_bytes};

    // DoD N4: a book opened from another app starts at the last page read, even when saving that
    // page is still waiting for the disk.
    #[test]
    fn opening_a_book_waits_for_its_last_page_to_be_saved() {
        let dir = std::env::temp_dir().join(format!("folio-settle-{}", std::process::id()));
        let library = Library::new(&dir);
        let shelf = Rc::new(LibraryShelf::new(library.clone()));
        let mut s = State {
            shelf: Some(shelf.clone()),
            ..State::default()
        };
        let epub = fixture::epub().unwrap();
        open_bytes(&mut s, Some(&library), epub.clone()).unwrap();
        let id = s.book.as_ref().unwrap().id.clone();
        shelf.later.write(move |l| {
            std::thread::sleep(Duration::from_millis(300));
            let spot = SavedSpot {
                chapter: 1,
                block: 0,
                byte: 0,
            };
            l.save_spot(&id, spot).unwrap();
        });
        open_bytes(&mut s, Some(&library), epub).unwrap();
        assert_eq!(s.book.as_ref().unwrap().at.chapter, 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
