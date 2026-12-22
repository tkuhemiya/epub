//! What the UI asks of the app: storing places, settings and highlights, listing the library, and
//! turning things into files. The app implements it over its library; the UI only calls it.

use std::io::{self, Read, Write};

use folio_core::{Friction, Highlight, History, Look, Settings, Status};

use crate::{Book, Spot};

/// A book on the home screen (DoD L8).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LibraryBook {
    pub id: String,
    pub title: String,
    pub author: String,
    /// Reading progress percentage (`0..=100`).
    pub percent: u8,
    /// Unix seconds when it was last opened.
    pub opened_at: i64,
    /// Where it stands: marked by the reader, or taken from the progress.
    pub status: Status,
    pub collections: Vec<String>,
}

/// A page read and turned away from (DoD R1, R2).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PageSeen {
    pub book: String,
    pub title: String,
    pub chapter: usize,
    pub words: u32,
    /// Every reading setting in effect, by name.
    pub settings: Vec<(&'static str, String)>,
}

/// Something to write to a file the reader picks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Export {
    /// The open book's highlights (H3).
    HighlightsMarkdown,
    HighlightsJson,
    /// The reading log (R6).
    LogCsv,
    LogJson,
    /// Everything (L10).
    Backup,
}

/// Something to read from a file the reader picks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Import {
    Books,
    /// A .ttf or .otf to read in (T11).
    Font,
    /// Highlights exported as JSON (H3).
    Highlights,
    Backup,
}

/// Only `save_spot` must be there; the rest default to nothing, for tests and scenes.
pub trait Shelf: std::fmt::Debug {
    fn save_spot(&self, book: &str, spot: Spot);

    /// Waits until everything saved so far can be read back, by anyone.
    fn settle(&self) {}

    /// A book was opened: the first page's reading time starts now (DoD R1).
    fn book_opened(&self, _book: &str) {}

    /// The app timestamps the page and logs it (DoD R1, R2, P4).
    fn page_read(&self, _page: &PageSeen) {}

    /// Something went wrong for the reader (DoD R3).
    fn friction(&self, _book: &str, _what: Friction) {}

    /// The reading history for the activity screen (P1). None where nothing is logged.
    fn history(&self) -> Option<History> {
        None
    }

    /// The reader's pace in words a minute, or the published one until there is enough (P5).
    fn words_per_minute(&self, _book: &str, fiction: bool) -> f32 {
        if fiction {
            folio_core::pace::FICTION_WPM
        } else {
            folio_core::pace::NON_FICTION_WPM
        }
    }

    fn save_settings(&self, _settings: &Settings) {}

    /// This book's own look. None forgets it, so the book follows the default again.
    fn save_look(&self, _book: &str, _look: Option<&Look>) {}

    /// Books for the home screen (DoD L8).
    fn library_books(&self) -> Vec<LibraryBook> {
        Vec::new()
    }

    /// Loads a book from the library by id, at its saved position, with its own look and
    /// highlights (DoD L7b, N4).
    fn load_book(&self, _id: &str) -> Option<Book> {
        None
    }

    /// The bytes of a book's cover picture.
    fn cover(&self, _id: &str) -> Option<Vec<u8>> {
        None
    }

    /// Stores the book's reading progress percentage for its library card.
    fn save_progress(&self, _book: &str, _percent: u8) {}

    fn save_status(&self, _book: &str, _status: Status) {}

    fn save_collections(&self, _book: &str, _collections: &[String]) {}

    fn save_highlights(&self, _book: &str, _highlights: &[Highlight]) {}

    /// What to call the file an export makes. `book` is the open book, for its highlights.
    ///
    /// # Errors
    /// With a message for the reader, when there is nothing to export.
    fn export_name(&self, _what: Export, _book: Option<&Book>) -> Result<String, String> {
        Err("Nothing to export.".to_owned())
    }

    /// Writes an export. A backup can be larger than memory, so it goes out as it is made.
    ///
    /// # Errors
    /// When the file can't be written.
    fn export(&self, _what: Export, _book: Option<&Book>, _out: &mut dyn Write) -> io::Result<()> {
        Ok(())
    }

    /// Takes in a file, and says what came of it. `book` is the open book, for highlights.
    ///
    /// # Errors
    /// With a message for the reader.
    fn import(
        &self,
        _what: Import,
        _name: &str,
        _file: &mut dyn Read,
        _book: Option<&mut Book>,
    ) -> Result<String, String> {
        Err("Nothing to import into.".to_owned())
    }

    /// Keeps a font file and returns the id settings will know it by (T11).
    ///
    /// # Errors
    /// With a message for the reader.
    fn save_font(&self, _bytes: &[u8]) -> Result<String, String> {
        Err("There is nowhere to keep that font.".to_owned())
    }

    /// Every font kept, as id and bytes.
    fn fonts(&self) -> Vec<(String, Vec<u8>)> {
        Vec::new()
    }

    /// Settings as saved, after a restore or an import changed them.
    fn settings(&self) -> Option<Settings> {
        None
    }

    /// Deletes the whole reading log (R6).
    fn delete_log(&self) {}

    /// The phone's time zone name, which places it well enough for sunset (V6).
    fn time_zone(&self) -> Option<String> {
        None
    }

    /// Hands a word to whatever dictionary the phone has.
    fn look_up(&self, _word: &str) {}
}
