//! Folio's library on disk (DoD L7b, N4).
//!
//! A book's identity is the SHA-256 of its bytes, so tapping the same file twice, or a copy of it
//! under another name, opens the same library entry. The library keeps its own copy, so a book
//! keeps working after the original is moved or deleted.
//!
//! Layout under the root directory:
//!
//! - `books/<id>.epub`: the private copy.
//! - `positions/<id>`: `chapter block byte`, replaced atomically on every page turn.
//! - `prefs`: `theme face`, replaced atomically like positions, so theme and type survive a relaunch.
//! - `reading-log`: one line per page read (R1), appended.
//! - `last`: the id of the book opened most recently, so the app reopens it.

mod images;
mod load;
mod log;
mod meta;
mod sha256;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub use images::image_size;
pub use load::{LoadedBook, load, load_chapter, load_epub};
pub use log::LoggedPage;
pub use meta::BookMeta;
pub use sha256::sha256_hex;

/// A saved reading position: chapter (spine index), block and byte in that chapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SavedSpot {
    pub chapter: usize,
    pub block: usize,
    pub byte: usize,
}

#[derive(Debug, Clone)]
pub struct Library {
    root: PathBuf,
}

impl Library {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Where the private copy of book `id` lives.
    pub fn book_path(&self, id: &str) -> PathBuf {
        self.root.join("books").join(format!("{id}.epub"))
    }

    /// Adds a book by its bytes and returns its id. Adding the same bytes again changes nothing.
    ///
    /// # Errors
    /// When the copy can't be written.
    pub fn add(&self, bytes: &[u8]) -> io::Result<String> {
        let id = sha256_hex(bytes);
        let path = self.book_path(&id);
        if !path.exists() {
            write_atomic(&path, bytes)?;
        }
        Ok(id)
    }

    /// Book ids in the library.
    pub fn ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = fs::read_dir(self.root.join("books"))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                e.file_name()
                    .to_str()?
                    .strip_suffix(".epub")
                    .map(str::to_owned)
            })
            .collect();
        ids.sort();
        ids
    }

    /// Saves where the reader is in book `id`. The file is replaced in one rename, so a crash or
    /// force-stop leaves either the old position or the new one, never a torn file (N4).
    ///
    /// # Errors
    /// When the position can't be written.
    pub fn save_spot(&self, id: &str, spot: SavedSpot) -> io::Result<()> {
        let line = format!("{} {} {}\n", spot.chapter, spot.block, spot.byte);
        write_atomic(&self.root.join("positions").join(id), line.as_bytes())
    }

    /// Remembers `id` as the book to reopen when the app starts.
    ///
    /// # Errors
    /// When the record can't be written.
    pub fn set_last(&self, id: &str) -> io::Result<()> {
        write_atomic(&self.root.join("last"), id.as_bytes())
    }

    /// The book opened most recently, if it is still in the library.
    #[must_use]
    pub fn last(&self) -> Option<String> {
        let id = fs::read_to_string(self.root.join("last")).ok()?;
        let id = id.trim();
        (!id.is_empty() && self.book_path(id).exists()).then(|| id.to_owned())
    }

    /// Saves the reader's theme and typeface. Replaced in one rename, like positions.
    ///
    /// # Errors
    /// When the file can't be written.
    pub fn save_prefs(&self, theme: &str, face: &str) -> io::Result<()> {
        let line = format!("{theme} {face}\n");
        write_atomic(&self.root.join("prefs"), line.as_bytes())
    }

    /// The saved theme and typeface ids, if any.
    #[must_use]
    pub fn prefs(&self) -> Option<(String, String)> {
        let text = fs::read_to_string(self.root.join("prefs")).ok()?;
        let mut parts = text.split_whitespace().map(str::to_owned);
        let theme = parts.next()?;
        let face = parts.next()?;
        Some((theme, face))
    }

    /// The saved position in book `id`, if any.
    pub fn spot(&self, id: &str) -> Option<SavedSpot> {
        let text = fs::read_to_string(self.root.join("positions").join(id)).ok()?;
        let mut numbers = text.split_whitespace().map(str::parse::<usize>);
        let chapter = numbers.next()?.ok()?;
        let block = numbers.next()?.ok()?;
        let byte = numbers.next()?.ok()?;
        Some(SavedSpot {
            chapter,
            block,
            byte,
        })
    }
}

pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let dir = path
        .parent()
        .ok_or_else(|| io::Error::other("no parent directory"))?;
    fs::create_dir_all(dir)?;
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let tmp = dir.join(format!(".{name}.tmp"));
    {
        let mut f = fs::File::create(&tmp)?;
        io::Write::write_all(&mut f, bytes)?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests;
