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

pub(crate) fn run(dir: &str) -> Result<(), String> {
    let mut paths: Vec<_> = std::fs::read_dir(dir)
        .map_err(|e| format!("{dir}: {e}"))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "epub"))
        .collect();
    paths.sort();
    let mut out = io::stdout().lock();
    let (mut failures, mut chapters) = (0usize, 0usize);
    for path in &paths {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let started = Instant::now();
        let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
        let mut book = match Epub::open(BufReader::new(file)) {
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
        "{} books, {chapters} chapters, {failures} failures",
        paths.len()
    )
    .map_err(|e| e.to_string())?;
    if failures == 0 {
        Ok(())
    } else {
        Err(format!("{failures} failures"))
    }
}
