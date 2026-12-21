//! Command-line surface over the same crates the app uses, for agents and debugging.
//!
//! - `folio-cli inspect <book.epub>`: metadata and spine.
//! - `folio-cli dump <book.epub> <spine-index>`: the document model of one chapter.
//! - `folio-cli corpus <dir>`: parse every chapter of every book; report failures (DoD L1).
//! - `folio-cli paginate <dir> [face] [justified]`: paginate every chapter at S24 FE size and
//!   check pages (N1, N3), in the default face or one named by id (`literata`, `garamond`, ...).
//!   `justified` sets the text justified and checks its word spacing too (T7).

mod bench;
mod corpus;
mod juggle;
mod paginate;

use std::fs::File;
use std::io::{self, BufReader, Write};
use std::process::ExitCode;

use folio_epub::Epub;

const USAGE: &str = "usage: folio-cli inspect <book.epub> | dump <book.epub> <spine-index> | corpus <dir> | paginate <dir> [face] [justified] | bench <book.epub> [--json <out.json>] [--check <budgets.json>] | juggle <book1.epub> [...] [--json <out.json>]";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.as_slice() {
        [cmd, path] if cmd == "inspect" => inspect(path),
        [cmd, path, index] if cmd == "dump" => dump(path, index),
        [cmd, dir] if cmd == "corpus" => corpus::run(dir),
        [cmd, dir, rest @ ..] if cmd == "paginate" && rest.len() <= 2 => {
            let justified = rest.iter().any(|a| a == "justified");
            let face = rest.iter().find(|a| *a != "justified").map(String::as_str);
            paginate::run(dir, face, justified)
        }
        [cmd, rest @ ..] if cmd == "bench" => bench::run(rest),
        [cmd, rest @ ..] if cmd == "juggle" => juggle::run(rest),
        _ => Err(USAGE.to_owned()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            let _ignored = writeln!(io::stderr().lock(), "{message}");
            ExitCode::FAILURE
        }
    }
}

fn open(path: &str) -> Result<Epub<BufReader<File>>, String> {
    let file = File::open(path).map_err(|e| format!("{path}: {e}"))?;
    Epub::open(BufReader::new(file)).map_err(|e| format!("{path}: {e}"))
}

fn inspect(path: &str) -> Result<(), String> {
    let book = open(path)?;
    let package = book.package();
    let meta = &package.metadata;
    let mut out = io::stdout().lock();
    let lines = [
        format!("title:    {}", meta.title.as_deref().unwrap_or("(none)")),
        format!("authors:  {}", meta.creators.join(", ")),
        format!("language: {}", meta.language.as_deref().unwrap_or("(none)")),
        format!("spine:    {} items", package.spine_len()),
    ];
    for line in lines {
        writeln!(out, "{line}").map_err(|e| e.to_string())?;
    }
    for i in 0..package.spine_len() {
        if let Some(item) = package.spine_item(i) {
            writeln!(out, "  {i:>3}  {}", item.path).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn dump(path: &str, index: &str) -> Result<(), String> {
    let mut book = open(path)?;
    let index: usize = index
        .parse()
        .map_err(|_| format!("not a spine index: {index}"))?;
    let chapter = corpus::chapter(&mut book, index)?;
    let mut out = io::stdout().lock();
    for (i, block) in chapter.blocks.iter().enumerate() {
        let s = &block.style;
        let body = match &block.content {
            folio_doc::BlockContent::Text { text, spans } => {
                format!("{} spans | {}", spans.len(), text.replace('\n', "⏎"))
            }
            other => format!("{other:?}"),
        };
        writeln!(
            out,
            "{i:>4} {:?} {:?} indent={:.2} mt={:.2} mb={:.2} ml={:.2} size={:.2}{} | {body}",
            s.role,
            s.align,
            s.indent_em,
            s.margin_top_em,
            s.margin_bottom_em,
            s.margin_left_em,
            s.text.size_em,
            if s.break_before { " BREAK" } else { "" },
        )
        .map_err(|e| e.to_string())?;
    }
    writeln!(
        out,
        "anchors: {}  notes: {}",
        chapter.anchors.len(),
        chapter.notes.len()
    )
    .map_err(|e| e.to_string())
}
