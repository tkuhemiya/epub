//! Your data as files: highlights as Markdown and JSON (DoD H3), the reading log as CSV and JSON
//! (R6), and one zip that holds everything (L10).

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::fs::File;
use std::io::{self, Read, Write};

use folio_core::highlight::to_markdown;
use folio_core::{Highlight, Marker};
use folio_library::{Library, LoggedFriction, LoggedPage};
use folio_ui::{Book, Export};
use serde_json::{Value, json};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

pub const NOT_HIGHLIGHTS: &str = "That file does not hold Folio highlights.";
const NOT_A_BACKUP: &str = "That file is not a Folio backup.";
/// Names the kind of JSON file, so another app's isn't taken for one.
const FORMAT: &str = "folio-highlights";

/// A file name from a title: letters and digits, words joined by hyphens.
fn slug(title: &str) -> String {
    let words: Vec<String> = title
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .take(6)
        .map(str::to_lowercase)
        .collect();
    if words.is_empty() {
        "book".to_owned()
    } else {
        words.join("-")
    }
}

/// What an export's file is called.
pub fn name(what: Export, book: Option<&Book>) -> Result<String, String> {
    let highlights = |extension: &str| {
        let book = book.ok_or("Open a book to save its highlights.")?;
        Ok(format!("{}-highlights.{extension}", slug(&book.title)))
    };
    let dated = |what: &str, extension: &str| {
        let t = rune::LocalTime::at(crate::shelf::now_secs().saturating_mul(1000));
        Ok(format!(
            "{what}-{}-{:02}-{:02}.{extension}",
            t.year, t.month, t.day
        ))
    };
    match what {
        Export::HighlightsMarkdown => highlights("md"),
        Export::HighlightsJson => highlights("json"),
        Export::LogCsv => dated("folio-reading-log", "csv"),
        Export::LogJson => dated("folio-reading-log", "json"),
        Export::Backup => dated("folio-backup", "zip"),
    }
}

pub fn write(
    library: &Library,
    what: Export,
    book: Option<&Book>,
    out: &mut dyn Write,
) -> io::Result<()> {
    let of = |make: &dyn Fn(&Book) -> String| book.map(make).unwrap_or_default();
    let text = match what {
        Export::HighlightsMarkdown => {
            of(&|b| to_markdown(&b.title, &b.about.author, &b.about.highlights))
        }
        Export::HighlightsJson => {
            of(&|b| highlights_to_json(&b.id, &b.title, &b.about.author, &b.about.highlights))
        }
        Export::LogCsv => log_to_csv(&library.reading_log(), &library.friction_log()),
        Export::LogJson => log_to_json(&library.reading_log(), &library.friction_log()),
        Export::Backup => return back_up(library, out),
    };
    out.write_all(text.as_bytes())
}

pub fn highlights_to_json(id: &str, title: &str, author: &str, highlights: &[Highlight]) -> String {
    let all: Vec<Value> = highlights
        .iter()
        .map(|h| {
            json!({
                "start": h.start,
                "end": h.end,
                "chapter": h.chapter,
                "chapter_title": h.chapter_title,
                "text": h.text,
                "note": h.note,
                "colour": h.marker.id(),
                "at": h.at,
            })
        })
        .collect();
    let file = json!({
        "format": FORMAT,
        "version": 1,
        "book": { "id": id, "title": title, "author": author },
        "highlights": all,
    });
    format!("{file:#}\n")
}

/// The id and title of the book a highlights file is about.
pub struct About {
    pub id: String,
    pub title: String,
}

pub fn highlights_from_json(text: &str) -> Result<(About, Vec<Highlight>), String> {
    let file: Value = serde_json::from_str(text).map_err(|_| NOT_HIGHLIGHTS.to_owned())?;
    if file["format"] != FORMAT {
        return Err(NOT_HIGHLIGHTS.to_owned());
    }
    let words = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let about = About {
        id: words(&file["book"]["id"]),
        title: words(&file["book"]["title"]),
    };
    let all = file["highlights"].as_array().map(Vec::as_slice);
    let highlights = all
        .unwrap_or_default()
        .iter()
        .filter_map(|h| {
            let chapter = usize::try_from(h["chapter"].as_u64()?).ok()?;
            Some(Highlight {
                start: h["start"].as_str()?.to_owned(),
                end: h["end"].as_str()?.to_owned(),
                chapter,
                chapter_title: words(&h["chapter_title"]),
                text: words(&h["text"]),
                note: words(&h["note"]),
                marker: h["colour"]
                    .as_str()
                    .and_then(Marker::from_id)
                    .unwrap_or_default(),
                at: h["at"].as_i64().unwrap_or(0),
            })
        })
        .collect();
    Ok((about, highlights))
}

/// Adds a file's highlights to the open book, replacing the ones on the same words, and
/// returns how many there were.
pub fn merge_highlights(book: &mut Book, text: &str) -> Result<usize, String> {
    let (about, new) = highlights_from_json(text)?;
    if about.id != book.id && about.title != book.title {
        return Err(format!("Those highlights are from “{}”.", about.title));
    }
    let count = new.len();
    let all = &mut book.about.highlights;
    all.retain(|h| !new.iter().any(|n| n.start == h.start && n.end == h.end));
    all.extend(new);
    // Reading order: by chapter, then by where each lands in it.
    let mut place = std::collections::HashMap::new();
    let chapters: BTreeSet<usize> = book.about.highlights.iter().map(|h| h.chapter).collect();
    for chapter in chapters {
        if let Some(content) = book.chapter(chapter) {
            for h in book
                .about
                .highlights
                .iter()
                .filter(|h| h.chapter == chapter)
            {
                place.insert(h.start.clone(), content.position_of_cfi(&h.start));
            }
        }
    }
    book.about
        .highlights
        .sort_by_key(|h| (h.chapter, place.get(&h.start).copied().flatten()));
    Ok(count)
}

/// "2026-12-21T19:30:05+05:30", which spreadsheets and people both read.
fn when(at: i64, offset: i32) -> String {
    let t = rune::LocalTime::at_offset(at.saturating_mul(1000), offset);
    let sign = if offset < 0 { '-' } else { '+' };
    let minutes = offset.abs() / 60;
    format!(
        "{}-{:02}-{:02}T{:02}:{:02}:{:02}{sign}{:02}:{:02}",
        t.year,
        t.month,
        t.day,
        t.hour,
        t.minute,
        t.second,
        minutes / 60,
        minutes % 60
    )
}

/// A CSV field, quoted when it has to be. A leading `=`, `+`, `-` or `@` would run as a formula
/// in a spreadsheet, so a book's title can't start with one.
fn field(text: &str) -> String {
    let safe = if text.starts_with(['=', '+', '@']) || text.starts_with('-') && text.len() > 1 {
        format!("'{text}")
    } else {
        text.to_owned()
    };
    if safe.contains(['"', ',', '\n', '\r']) {
        format!("\"{}\"", safe.replace('"', "\"\""))
    } else {
        safe
    }
}

/// The whole log, a row per page and per snag, with a column for each setting (R6).
pub fn log_to_csv(pages: &[LoggedPage], friction: &[LoggedFriction]) -> String {
    let names: BTreeSet<&str> = pages
        .iter()
        .flat_map(|p| p.settings.iter().map(|(k, _)| k.as_str()))
        .collect();
    let head = [
        "kind", "time", "book", "title", "chapter", "seconds", "words",
    ];
    let mut rows = vec![
        head.into_iter()
            .chain(names.iter().copied())
            .map(field)
            .collect::<Vec<_>>(),
    ];
    let mut all: Vec<(i64, Vec<String>)> = Vec::new();
    for p in pages {
        let mut row = vec![
            "page".to_owned(),
            when(p.at, p.offset),
            field(&p.book),
            field(&p.title),
            (p.chapter + 1).to_string(),
            p.dwell_secs.to_string(),
            p.words.to_string(),
        ];
        for name in &names {
            let value = p.settings.iter().find(|(k, _)| k == name);
            row.push(value.map(|(_, v)| field(v)).unwrap_or_default());
        }
        all.push((p.at, row));
    }
    for f in friction {
        let mut row = vec![field(&f.kind), when(f.at, f.offset), field(&f.book)];
        row.resize(head.len() + names.len(), String::new());
        all.push((f.at, row));
    }
    all.sort_by_key(|(at, _)| *at);
    rows.extend(all.into_iter().map(|(_, row)| row));
    rows.iter().map(|r| r.join(",") + "\r\n").collect()
}

pub fn log_to_json(pages: &[LoggedPage], friction: &[LoggedFriction]) -> String {
    let pages: Vec<Value> = pages
        .iter()
        .map(|p| {
            let settings: serde_json::Map<String, Value> = p
                .settings
                .iter()
                .map(|(k, v)| (k.clone(), Value::from(v.as_str())))
                .collect();
            json!({
                "time": when(p.at, p.offset),
                "book": p.book,
                "title": p.title,
                "chapter": p.chapter + 1,
                "seconds": p.dwell_secs,
                "words": p.words,
                "settings": settings,
            })
        })
        .collect();
    let friction: Vec<Value> = friction
        .iter()
        .map(|f| json!({ "time": when(f.at, f.offset), "kind": f.kind, "book": f.book }))
        .collect();
    let file = json!({
        "format": "folio-reading-log",
        "version": 1,
        "pages": pages,
        "friction": friction,
    });
    format!("{file:#}\n")
}

/// Streams the library into a zip, so its size never has to fit in memory. Books are already
/// compressed; they are stored as they are.
fn back_up(library: &Library, out: &mut dyn Write) -> io::Result<()> {
    let mut zip = ZipWriter::new_stream(out);
    for (name, path) in library.backup_files() {
        let method = if name.starts_with("books/") {
            CompressionMethod::Stored
        } else {
            CompressionMethod::Deflated
        };
        let options = SimpleFileOptions::default()
            .compression_method(method)
            .large_file(path.metadata()?.len() > u64::from(u32::MAX / 2));
        zip.start_file(name, options)?;
        io::copy(&mut File::open(path)?, &mut zip)?;
    }
    zip.finish()?;
    Ok(())
}

/// Puts a backup back. Every name is checked before the first file is touched, so the wrong zip
/// changes nothing.
pub fn restore(library: &Library, file: &mut dyn Read) -> Result<String, String> {
    let failed = |_| "The backup could not be read to its end.".to_owned();
    // Zips are read from their end, so the file comes into the app's own storage first.
    let copy = library.root().join("restoring.zip");
    std::fs::create_dir_all(library.root()).map_err(failed)?;
    let copied = File::create(&copy).and_then(|mut to| io::copy(file, &mut to));
    let result = copied.map_err(failed).and_then(|_| unpack(library, &copy));
    let _tidied = std::fs::remove_file(copy);
    result
}

fn unpack(library: &Library, copy: &std::path::Path) -> Result<String, String> {
    let file = File::open(copy).map_err(|_| NOT_A_BACKUP.to_owned())?;
    let mut zip = ZipArchive::new(file).map_err(|_| NOT_A_BACKUP.to_owned())?;
    let known =
        |name: zip::result::ZipResult<_>| name.is_ok_and(|n: Cow<'_, str>| Library::knows(&n));
    if zip.is_empty() || !zip.file_names().all(known) {
        return Err(NOT_A_BACKUP.to_owned());
    }
    let mut books = 0;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|_| NOT_A_BACKUP.to_owned())?;
        let name = entry.name().map(Cow::into_owned);
        let name = name.map_err(|_| NOT_A_BACKUP.to_owned())?;
        let mut bytes = Vec::new();
        entry
            .read_to_end(&mut bytes)
            .and_then(|_| library.restore_file(&name, &bytes))
            .map_err(|_| format!("The backup stopped at {name}."))?;
        books += u32::from(name.starts_with("books/"));
    }
    Ok(match books {
        1 => "Restored, with 1 book.".to_owned(),
        n => format!("Restored, with {n} books."),
    })
}

#[cfg(test)]
#[path = "export_tests.rs"]
mod tests;
