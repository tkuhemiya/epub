//! The reading log on disk (DoD R1): one line per page read, appended as you read.
//!
//! `reading-log` under the library root holds lines of
//! `<unix secs> <utc offset secs> <dwell secs> <words> <book id> <title…>`.
//! A crash mid-append can leave a torn last line; reading skips any line that doesn't parse.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};

use crate::Library;

/// One page read, as logged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoggedPage {
    pub at: i64,
    pub offset: i32,
    pub dwell_secs: u32,
    pub words: u32,
    pub book: String,
    pub title: String,
}

impl Library {
    /// Appends a page read to the log.
    ///
    /// # Errors
    /// When the log can't be written.
    pub fn log_page(&self, page: &LoggedPage) -> io::Result<()> {
        fs::create_dir_all(self.root())?;
        // One line per write, so a page is logged whole or (on a crash) left torn and skipped.
        let title: String = page
            .title
            .chars()
            .map(|c| if c == '\n' { ' ' } else { c })
            .collect();
        let line = format!(
            "{} {} {} {} {} {}\n",
            page.at, page.offset, page.dwell_secs, page.words, page.book, title
        );
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.root().join("reading-log"))?
            .write_all(line.as_bytes())
    }

    /// Every page in the log, oldest first.
    #[must_use]
    pub fn reading_log(&self) -> Vec<LoggedPage> {
        let text = fs::read_to_string(self.root().join("reading-log")).unwrap_or_default();
        // Every whole line ends in a newline; anything after the last one is a torn append.
        let whole = text.rfind('\n').map_or("", |end| &text[..end]);
        whole.lines().filter_map(parse).collect()
    }
}

fn parse(line: &str) -> Option<LoggedPage> {
    let mut parts = line.splitn(6, ' ');
    let at = parts.next()?.parse().ok()?;
    let offset = parts.next()?.parse().ok()?;
    let dwell_secs = parts.next()?.parse().ok()?;
    let words = parts.next()?.parse().ok()?;
    let book = parts.next()?.to_owned();
    if book.is_empty() {
        return None;
    }
    let title = parts.next().unwrap_or("").to_owned();
    Some(LoggedPage {
        at,
        offset,
        dwell_secs,
        words,
        book,
        title,
    })
}
