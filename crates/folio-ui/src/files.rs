//! Files the reader picks: saving exports and backups (DoD H3, R6, L10), and taking in books,
//! fonts (T11), highlights and backups.

use std::io::Write;

use rune::{FileDialogOptions, Tx};

use crate::state::State;
use crate::{Export, Import};

/// Asks where the file should go, then makes it.
pub fn save(s: &mut State, what: Export, tx: &mut Tx) {
    let Some(shelf) = s.shelf.clone() else { return };
    let name = match shelf.export_name(what, s.book.as_ref()) {
        Ok(name) => name,
        Err(why) => {
            s.open_error = Some(why);
            return;
        }
    };
    let options = FileDialogOptions {
        title: "Save".to_owned(),
        file_name: Some(name.clone()),
        ..FileDialogOptions::default()
    };
    tx.pick_save_file(options, move |s: &mut State, picked, _tx: &mut Tx| {
        s.open_error = match picked {
            Ok(None) => return,
            Ok(Some(handle)) => {
                let written = handle.writer().and_then(|mut out| {
                    shelf.export(what, s.book.as_ref(), &mut out)?;
                    out.flush()
                });
                Some(match written {
                    Ok(()) => format!("Saved {name}."),
                    Err(_) => "That file could not be written.".to_owned(),
                })
            }
            Err(_) => Some("The file picker could not open.".to_owned()),
        };
    });
}

/// Asks for a file and takes it in.
pub fn take(what: Import, tx: &mut Tx) {
    let (title, kinds): (&str, &[&str]) = match what {
        Import::Books => ("Add books", &["epub"]),
        Import::Font => ("Add a font", &["ttf", "otf"]),
        Import::Highlights => ("Import highlights", &["json"]),
        Import::Backup => ("Restore a backup", &["zip"]),
    };
    let options = FileDialogOptions {
        title: title.to_owned(),
        filters: vec![(
            title.to_owned(),
            kinds.iter().map(|k| (*k).to_owned()).collect(),
        )],
        ..FileDialogOptions::default()
    };
    tx.pick_files(options, move |s: &mut State, picked, _tx: &mut Tx| {
        let Ok(picked) = picked else {
            s.open_error = Some("The file picker could not open.".to_owned());
            return;
        };
        for handle in picked.into_iter().flatten() {
            if let Ok(mut file) = handle.reader() {
                s.import(what, handle.name(), &mut file);
            } else {
                s.open_error = Some("That file could not be read.".to_owned());
            }
        }
    });
}
