//! What goes into a backup and how one is put back (DoD L10). The app packs the files; this says
//! which they are, and refuses names a backup has no business holding.

use std::fs;
use std::io;
use std::path::PathBuf;

use crate::{Library, log, write_atomic};

/// Folders of files named by book or font. Covers aren't here: they come out of the books again.
const FOLDERS: [&str; 6] = ["books", "positions", "looks", "highlights", "meta", "fonts"];
const FILES: [&str; 2] = ["prefs", "last"];
const LOGS: [&str; 3] = [log::READING, log::SETTINGS, log::FRICTION];

impl Library {
    /// Every file a backup holds, as its name in the backup and where it is.
    #[must_use]
    pub fn backup_files(&self) -> Vec<(String, PathBuf)> {
        let mut out: Vec<(String, PathBuf)> = FILES
            .iter()
            .chain(&LOGS)
            .map(|f| ((*f).to_owned(), self.root().join(f)))
            .filter(|(_, path)| path.is_file())
            .collect();
        for folder in FOLDERS {
            let listed = fs::read_dir(self.root().join(folder));
            for entry in listed.into_iter().flatten().flatten() {
                let name = entry.file_name();
                if let Some(name) = name.to_str().filter(|n| safe(n)) {
                    out.push((format!("{folder}/{name}"), entry.path()));
                }
            }
        }
        out.sort();
        out
    }

    /// Whether `name` is something a backup can hold.
    #[must_use]
    pub fn knows(name: &str) -> bool {
        match name.split_once('/') {
            Some((folder, file)) => FOLDERS.contains(&folder) && safe(file),
            None => FILES.contains(&name) || LOGS.contains(&name),
        }
    }

    /// Puts one file of a backup back. Logs gain the lines they lack; anything else is replaced.
    /// Books only in this library stay.
    ///
    /// # Errors
    /// When the name isn't one a backup holds, or the file can't be written.
    pub fn restore_file(&self, name: &str, bytes: &[u8]) -> io::Result<()> {
        if !Self::knows(name) {
            return Err(io::Error::other("not part of a backup"));
        }
        if LOGS.contains(&name) {
            return self.merge_log(name, bytes);
        }
        write_atomic(&self.root().join(name), bytes)
    }
}

/// A plain file name: no folders, nothing hidden, nothing that climbs out.
fn safe(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}
