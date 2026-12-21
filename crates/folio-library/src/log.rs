//! The reading log on disk (DoD R1–R3), appended as you read. Three files under the library root:
//!
//! - `reading-log`: a line per page read,
//!   `2 <unix secs> <utc offset> <dwell secs> <words> <settings> <chapter> <book id> <title…>`.
//!   Lines from before settings were logged lack the `2`, the settings and the chapter.
//! - `log-settings`: a line per distinct set of settings, `<settings>` then tab-separated
//!   `name=value` pairs. Pages name a set by the start of its hash.
//! - `friction-log`: `<unix secs> <utc offset> <kind> <book id>`.
//!
//! A crash mid-append can leave a torn last line; reading skips any line that doesn't parse.

use std::collections::{HashMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};

use crate::{Library, sha256_hex};

pub(crate) const READING: &str = "reading-log";
pub(crate) const SETTINGS: &str = "log-settings";
pub(crate) const FRICTION: &str = "friction-log";

/// One page read, as logged.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LoggedPage {
    pub at: i64,
    pub offset: i32,
    pub dwell_secs: u32,
    pub words: u32,
    pub book: String,
    pub title: String,
    pub chapter: u32,
    /// The settings it was read in, as `(name, value)`. Empty for pages logged before R2.
    pub settings: Vec<(String, String)>,
}

/// Something that got in the way of reading (R3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoggedFriction {
    pub at: i64,
    pub offset: i32,
    pub kind: String,
    pub book: String,
}

/// Text that stays on its line and in its field.
fn tidy(text: &str) -> String {
    text.replace(['\n', '\r', '\t'], " ")
}

impl Library {
    /// One write a line, so a line is logged whole or (on a crash) left torn and skipped.
    fn append(&self, file: &str, line: &str) -> io::Result<()> {
        fs::create_dir_all(self.root())?;
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.root().join(file))?
            .write_all(line.as_bytes())
    }

    /// The whole lines of a log: anything after the last newline is a torn append.
    pub(crate) fn log_lines(&self, file: &str) -> Vec<String> {
        let text = fs::read(self.root().join(file)).unwrap_or_default();
        let text = String::from_utf8_lossy(&text);
        let whole = text.rfind('\n').map_or("", |end| &text[..end]);
        whole.lines().map(str::to_owned).collect()
    }

    /// Appends a page read to the log.
    ///
    /// # Errors
    /// When the log can't be written.
    pub fn log_page(&self, page: &LoggedPage) -> io::Result<()> {
        let settings = self.log_settings(&page.settings)?;
        let line = format!(
            "2 {} {} {} {} {settings} {} {} {}\n",
            page.at,
            page.offset,
            page.dwell_secs,
            page.words,
            page.chapter,
            page.book,
            tidy(&page.title)
        );
        self.append(READING, &line)
    }

    /// Writes a set of settings down once and returns the name pages know it by.
    fn log_settings(&self, settings: &[(String, String)]) -> io::Result<String> {
        let pairs: Vec<String> = settings
            .iter()
            .map(|(k, v)| tidy(&format!("{k}={v}")))
            .collect();
        let pairs = pairs.join("\t");
        let hash = sha256_hex(pairs.as_bytes());
        let id = hash.get(..12).unwrap_or(&hash).to_owned();
        let known = self
            .log_lines(SETTINGS)
            .iter()
            .any(|l| l.split('\t').next() == Some(id.as_str()));
        if !known {
            self.append(SETTINGS, &format!("{id}\t{pairs}\n"))?;
        }
        Ok(id)
    }

    /// Every page in the log, oldest first.
    #[must_use]
    pub fn reading_log(&self) -> Vec<LoggedPage> {
        let settings: HashMap<String, Vec<(String, String)>> = self
            .log_lines(SETTINGS)
            .iter()
            .filter_map(|line| {
                let (id, pairs) = line.split_once('\t')?;
                let pairs = pairs.split('\t').filter_map(|p| p.split_once('='));
                let owned = pairs.map(|(k, v)| (k.to_owned(), v.to_owned()));
                Some((id.to_owned(), owned.collect()))
            })
            .collect();
        self.log_lines(READING)
            .iter()
            .filter_map(|line| match line.strip_prefix("2 ") {
                Some(rest) => page(rest, &settings),
                None => page_v1(line),
            })
            .collect()
    }

    /// Appends something that got in the way (R3).
    ///
    /// # Errors
    /// When the log can't be written.
    pub fn log_friction(&self, f: &LoggedFriction) -> io::Result<()> {
        let line = format!("{} {} {} {}\n", f.at, f.offset, f.kind, f.book);
        self.append(FRICTION, &line)
    }

    #[must_use]
    pub fn friction_log(&self) -> Vec<LoggedFriction> {
        let parse = |line: &String| {
            let mut parts = line.split(' ');
            Some(LoggedFriction {
                at: parts.next()?.parse().ok()?,
                offset: parts.next()?.parse().ok()?,
                kind: parts.next()?.to_owned(),
                book: parts.next()?.to_owned(),
            })
        };
        self.log_lines(FRICTION).iter().filter_map(parse).collect()
    }

    /// Deletes every row of every log (R6).
    ///
    /// # Errors
    /// When a file is there and can't be removed.
    pub fn delete_log(&self) -> io::Result<()> {
        for file in [READING, SETTINGS, FRICTION] {
            let path = self.root().join(file);
            if path.exists() {
                fs::remove_file(path)?;
            }
        }
        Ok(())
    }

    /// Adds the lines of another copy of a log that this one lacks, oldest first for the ones
    /// that start with a time.
    pub(crate) fn merge_log(&self, file: &str, other: &[u8]) -> io::Result<()> {
        let mut lines = self.log_lines(file);
        let known: HashSet<String> = lines.iter().cloned().collect();
        let other = String::from_utf8_lossy(other);
        let whole = other.rfind('\n').map_or("", |end| &other[..end]);
        let new = whole.lines().filter(|l| !known.contains(*l));
        lines.extend(new.map(str::to_owned));
        if file != SETTINGS {
            lines.sort_by_key(|l| {
                let time = l.strip_prefix("2 ").unwrap_or(l);
                time.split(' ').next().and_then(|t| t.parse::<i64>().ok())
            });
        }
        let mut text = lines.join("\n");
        if !text.is_empty() {
            text.push('\n');
        }
        crate::write_atomic(&self.root().join(file), text.as_bytes())
    }
}

fn page(line: &str, settings: &HashMap<String, Vec<(String, String)>>) -> Option<LoggedPage> {
    let mut parts = line.splitn(8, ' ');
    let mut next = || parts.next();
    Some(LoggedPage {
        at: next()?.parse().ok()?,
        offset: next()?.parse().ok()?,
        dwell_secs: next()?.parse().ok()?,
        words: next()?.parse().ok()?,
        settings: settings.get(next()?).cloned().unwrap_or_default(),
        chapter: next()?.parse().ok()?,
        book: next().filter(|b| !b.is_empty())?.to_owned(),
        title: next().unwrap_or("").to_owned(),
    })
}

fn page_v1(line: &str) -> Option<LoggedPage> {
    let mut parts = line.splitn(6, ' ');
    let mut next = || parts.next();
    Some(LoggedPage {
        at: next()?.parse().ok()?,
        offset: next()?.parse().ok()?,
        dwell_secs: next()?.parse().ok()?,
        words: next()?.parse().ok()?,
        book: next().filter(|b| !b.is_empty())?.to_owned(),
        title: next().unwrap_or("").to_owned(),
        ..LoggedPage::default()
    })
}
