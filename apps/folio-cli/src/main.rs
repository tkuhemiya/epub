//! `folio-cli inspect <book.epub>` prints what the app's EPUB reader sees in a book.

use std::fs::File;
use std::io::{self, BufReader, Write};
use std::process::ExitCode;

use folio_epub::Epub;

const USAGE: &str = "usage: folio-cli inspect <book.epub>";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.as_slice() {
        [cmd, path] if cmd == "inspect" => inspect(path),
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

fn inspect(path: &str) -> Result<(), String> {
    let file = File::open(path).map_err(|e| format!("{path}: {e}"))?;
    let book = Epub::open(BufReader::new(file)).map_err(|e| format!("{path}: {e}"))?;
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
