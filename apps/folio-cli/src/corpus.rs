//! Runs every chapter of every EPUB in a directory through the parser.

use std::io::{self, BufReader, Read, Seek, Write};
use std::time::Instant;

use folio_doc::{Chapter, Styling, parse_chapter};
use folio_epub::Epub;

/// Parses spine item `index` with its stylesheets.
pub(crate) fn chapter<R: Read + Seek>(book: &mut Epub<R>, index: usize) -> Result<Chapter, String> {
    let path = book
        .package()
        .spine_item(index)
        .map(|i| i.path.clone())
        .ok_or("no such spine item")?;
    let bytes = book.spine_item(index).map_err(|e| e.to_string())?;
    let xhtml = String::from_utf8_lossy(&bytes).into_owned();
    let mut load = |p: &str| {
        book.resource(p)
            .ok()
            .map(|b| String::from_utf8_lossy(&b).into_owned())
    };
    parse_chapter(&xhtml, &path, Styling::Publisher, &mut load).map_err(|e| format!("{path}: {e}"))
}

/// A book from the corpus directory, opened, or why it couldn't be.
pub(crate) type CorpusBook = (String, Result<Epub<BufReader<std::fs::File>>, String>);

/// The EPUBs in `dir`, by file name, each opened or with its error.
pub(crate) fn books(dir: &str) -> Result<Vec<CorpusBook>, String> {
    let mut paths: Vec<_> = std::fs::read_dir(dir)
        .map_err(|e| format!("{dir}: {e}"))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "epub"))
        .collect();
    paths.sort();
    Ok(paths
        .into_iter()
        .map(|path| {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let book = std::fs::File::open(&path)
                .map_err(|e| e.to_string())
                .and_then(|f| Epub::open(BufReader::new(f)).map_err(|e| e.to_string()));
            (name, book)
        })
        .collect())
}

pub(crate) fn run(dir: &str) -> Result<(), String> {
    let books = books(dir)?;
    let count = books.len();
    let mut out = io::stdout().lock();
    let (mut failures, mut chapters) = (0usize, 0usize);
    for (name, book) in books {
        let started = Instant::now();
        let mut book = match book {
            Ok(b) => b,
            Err(e) => {
                failures += 1;
                writeln!(out, "FAIL {name}: {e}").map_err(|e| e.to_string())?;
                continue;
            }
        };
        let (mut blocks, mut chars, mut empty) = (0usize, 0usize, 0usize);
        for i in 0..book.package().spine_len() {
            chapters += 1;
            match chapter(&mut book, i) {
                Ok(c) => {
                    blocks += c.blocks.len();
                    chars += c.char_count();
                    empty += usize::from(c.blocks.is_empty());
                }
                Err(e) => {
                    failures += 1;
                    writeln!(out, "FAIL {name} #{i}: {e}").map_err(|e| e.to_string())?;
                }
            }
        }
        let ms = started.elapsed().as_millis();
        writeln!(
            out,
            "ok   {name}: {blocks} blocks, {chars} chars, {empty} empty chapters, {ms} ms"
        )
        .map_err(|e| e.to_string())?;
    }
    writeln!(
        out,
        "{count} books, {chapters} chapters, {failures} failures"
    )
    .map_err(|e| e.to_string())?;
    if failures == 0 {
        Ok(())
    } else {
        Err(format!("{failures} failures"))
    }
}
