//! Every Rust source stays small enough to read in one sitting.

use std::fs;
use std::path::{Path, PathBuf};

use crate::Result;

pub const MAX_LINES: usize = 600;
const SOURCE_DIRS: &[&str] = &["apps", "crates", "xtask"];

pub fn rust_sources(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for dir in SOURCE_DIRS {
        walk(&root.join(dir), &mut out);
    }
    out.sort();
    out
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n != "target") {
                walk(&path, out);
            }
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

pub fn check(root: &Path) -> Result {
    let mut problems = Vec::new();
    for path in rust_sources(root) {
        let lines = fs::read_to_string(&path)
            .map_err(|e| e.to_string())?
            .lines()
            .count();
        if lines > MAX_LINES {
            let rel = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .display()
                .to_string();
            problems.push(format!("{rel}: {lines} lines (max {MAX_LINES}). Split it."));
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}
