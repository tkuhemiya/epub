//! Lightweight cached book metadata for the home-screen library (DoD L8).
//!
//! Stored under `meta/<id>` as four lines (`opened_at`, `percent`, `title`, `author`) so listing
//! previously opened books never re-parses chapter XHTML. Books added before this file existed
//! fall back to reading only the EPUB package metadata once, then cache it.

use std::fs;
use std::io::{self, Cursor};
use std::path::Path;

use folio_epub::Epub;

use crate::{Library, write_atomic};

/// Summary shown on a home-screen library card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookMeta {
    pub id: String,
    pub title: String,
    pub author: String,
    /// Unix seconds when the book was last opened.
    pub opened_at: i64,
    /// Reading progress percentage (`0..=100`).
    pub percent: u8,
}

impl Library {
    fn meta_path(&self, id: &str) -> std::path::PathBuf {
        self.root().join("meta").join(id)
    }

    /// Saves card metadata atomically for book `id`.
    ///
    /// # Errors
    /// When the metadata file can't be written.
    pub fn save_meta(&self, meta: &BookMeta) -> io::Result<()> {
        let title = one_line(&meta.title);
        let author = one_line(&meta.author);
        let body = format!(
            "{}\n{}\n{title}\n{author}\n",
            meta.opened_at,
            meta.percent.min(100)
        );
        write_atomic(&self.meta_path(&meta.id), body.as_bytes())
    }

    /// Reads cached card metadata for book `id`.
    #[must_use]
    pub fn meta(&self, id: &str) -> Option<BookMeta> {
        let text = fs::read_to_string(self.meta_path(id)).ok()?;
        let mut lines = text.lines();
        let opened_at = lines.next()?.trim().parse::<i64>().ok()?;
        let percent = lines.next()?.trim().parse::<u8>().ok()?.min(100);
        let title = lines.next()?.trim().to_owned();
        let author = lines.next().unwrap_or("").trim().to_owned();
        Some(BookMeta {
            id: id.to_owned(),
            title: if title.is_empty() {
                "Untitled".to_owned()
            } else {
                title
            },
            author,
            opened_at,
            percent,
        })
    }

    /// Updates only the saved reading percentage for book `id` if metadata exists.
    ///
    /// # Errors
    /// When the updated metadata can't be written.
    pub fn save_percent(&self, id: &str, percent: u8) -> io::Result<()> {
        let Some(mut meta) = self.meta(id) else {
            return Ok(());
        };
        let clamped = percent.min(100);
        if meta.percent == clamped {
            return Ok(());
        }
        meta.percent = clamped;
        self.save_meta(&meta)
    }

    /// Lists books in the library, most recently opened first.
    #[must_use]
    pub fn entries(&self) -> Vec<BookMeta> {
        let mut out: Vec<BookMeta> = self
            .ids()
            .into_iter()
            .filter_map(|id| {
                if let Some(meta) = self.meta(&id) {
                    return Some(meta);
                }
                let meta = read_epub_meta(&id, &self.book_path(&id))?;
                let _cached = self.save_meta(&meta);
                Some(meta)
            })
            .collect();
        out.sort_by(|a, b| {
            b.opened_at
                .cmp(&a.opened_at)
                .then_with(|| a.title.cmp(&b.title))
        });
        out
    }
}

fn read_epub_meta(id: &str, path: &Path) -> Option<BookMeta> {
    let bytes = fs::read(path).ok()?;
    let epub = Epub::open(Cursor::new(bytes)).ok()?;
    let md = &epub.package().metadata;
    let title = md
        .title
        .as_deref()
        .map(one_line)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Untitled".to_owned());
    let author = md
        .creators
        .iter()
        .map(|c| one_line(c))
        .filter(|c| !c.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    Some(BookMeta {
        id: id.to_owned(),
        title,
        author,
        opened_at: 0,
        percent: 0,
    })
}

fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}
