//! Measures opening books from Files (first import + open) vs juggling books from the Library.
//!
//! Mirrors `apps/folio/src/open.rs` (`open_path` vs `LibraryShelf::load_book`) so improvements to
//! library open (skipping re-hashing, avoiding full-buffer clones, lazy chapter parsing) and file
//! open (DoD L7, L7b, Q3) show up directly in CI.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, BufReader, Cursor, Read, Seek, Write};
use std::path::Path;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use folio_doc::Styling;
use folio_epub::Epub;
use folio_layout::paginate;
use folio_library::{BookMeta, Library, Standing, load_chapter};
use folio_ui::{RuneMeasure, State, measuring_fonts};
use serde_json::{Value, json};

fn ms(d: std::time::Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn rss_and_hwm_kb() -> (u64, u64) {
    let Ok(text) = fs::read_to_string("/proc/self/status") else {
        return (0, 0);
    };
    let mut rss = 0;
    let mut hwm = 0;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            rss = rest
                .split_whitespace()
                .next()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
        } else if let Some(rest) = line.strip_prefix("VmHWM:") {
            hwm = rest
                .split_whitespace()
                .next()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
        }
    }
    (rss, hwm)
}

fn pct(samples: &mut [f64], p: usize) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    samples.sort_by(f64::total_cmp);
    let idx = (samples.len().saturating_sub(1) * p) / 100;
    samples.get(idx).copied().unwrap_or(0.0)
}

fn open_lazy_epub<R: Read + Seek>(
    lib: &Library,
    id: &str,
    container: &mut Epub<R>,
    settings: &folio_layout::Settings,
) -> Result<(), String> {
    let meta = &container.package().metadata;
    let title = meta.title.clone().unwrap_or_else(|| "Untitled".to_owned());
    let author = meta.creators.join(", ");
    let _sizes = container.spine_sizes();
    let mut css_cache = HashMap::new();
    let (ch, imgs, _) = load_chapter(container, 0, Styling::Publisher, &mut css_cache);
    let _layout = paginate(
        &ch,
        settings,
        &mut RuneMeasure::new(settings.typography.face),
        &|p| {
            imgs.get(p).map(|&(w, h)| {
                (
                    f32::from(u16::try_from(w).unwrap_or(u16::MAX)),
                    f32::from(u16::try_from(h).unwrap_or(u16::MAX)),
                )
            })
        },
    );
    lib.save_meta(&BookMeta {
        id: id.to_owned(),
        title,
        author,
        opened_at: 0,
        percent: 0,
        standing: Standing::default(),
    })
    .map_err(|e| e.to_string())?;
    lib.set_last(id).map_err(|e| e.to_string())?;
    Ok(())
}

/// Mirrors `open_path` -> `build_book` (single ZIP open, no buffer clone, lazy ch 0).
fn open_from_path(
    lib: &Library,
    path: &Path,
    settings: &folio_layout::Settings,
) -> Result<(String, f64), String> {
    let t0 = Instant::now();
    let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let id = lib.add(&bytes).map_err(|e| e.to_string())?;
    let mut container = Epub::open(Cursor::new(bytes)).map_err(|e| e.to_string())?;
    open_lazy_epub(lib, &id, &mut container, settings)?;
    Ok((id, ms(t0.elapsed())))
}

/// Mirrors `LibraryShelf::load_book` (`BufReader<File>`, no SHA-256 re-hash, lazy ch 0).
fn open_from_library(
    lib: &Library,
    id: &str,
    settings: &folio_layout::Settings,
) -> Result<f64, String> {
    let t0 = Instant::now();
    let file = File::open(lib.book_path(id)).map_err(|e| e.to_string())?;
    let mut container = Epub::open(BufReader::new(file)).map_err(|e| e.to_string())?;
    open_lazy_epub(lib, id, &mut container, settings)?;
    Ok(ms(t0.elapsed()))
}

fn summarize(times: &[f64]) -> Value {
    let mut sorted = times.to_vec();
    let total: f64 = sorted.iter().copied().sum();
    json!({
        "count": sorted.len(),
        "total_ms": round2(total),
        "median_ms": round2(pct(&mut sorted, 50)),
        "p95_ms": round2(pct(&mut sorted, 95)),
        "max_ms": round2(pct(&mut sorted, 100)),
    })
}

pub(crate) fn run(args: &[String]) -> Result<(), String> {
    let mut json_out = None;
    let mut books = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args.get(i).map(String::as_str) {
            Some("--json") => {
                json_out = args.get(i + 1).map(String::as_str);
                i += 2;
            }
            Some(path) => {
                books.push(path.to_owned());
                i += 1;
            }
            None => break,
        }
    }
    if books.is_empty() {
        return Err(
            "usage: folio-cli juggle <book1.epub> [book2.epub ...] [--json <out.json>]".to_owned(),
        );
    }

    let _fonts = measuring_fonts();
    let settings = State::default().page_settings(412.0, 892.0, 0.0, 0.0, false);
    let tmp_dir = std::env::temp_dir().join(format!(
        "folio-juggle-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    ));
    let lib = Library::new(&tmp_dir);

    // Phase 1: open each book from Files (cold import + SHA-256 copy + parse + paginate ch 0).
    let mut ids = Vec::with_capacity(books.len());
    let mut file_times = Vec::with_capacity(books.len());
    let mut file_per_book = serde_json::Map::new();
    for path in &books {
        let (id, elapsed) = open_from_path(&lib, Path::new(path), &settings)?;
        file_per_book.insert(path.clone(), json!(round2(elapsed)));
        file_times.push(elapsed);
        ids.push((path.clone(), id));
    }

    // Phase 2: juggle across all library books for 3 rounds to measure switch time & retention.
    let mut lib_times = Vec::with_capacity(ids.len() * 3);
    let mut lib_per_book: std::collections::BTreeMap<String, Vec<f64>> =
        std::collections::BTreeMap::new();
    let mut round_rss_kb = Vec::with_capacity(3);
    for _ in 0..3 {
        for (path, id) in &ids {
            let elapsed = open_from_library(&lib, id, &settings)?;
            lib_times.push(elapsed);
            lib_per_book.entry(path.clone()).or_default().push(elapsed);
        }
        round_rss_kb.push(rss_and_hwm_kb().0);
    }

    let _cleanup = fs::remove_dir_all(&tmp_dir);
    let (_, peak_hwm_kb) = rss_and_hwm_kb();
    let first_rss = round_rss_kb.first().copied().unwrap_or(0);
    let last_rss = round_rss_kb.last().copied().unwrap_or(0);
    let growth_kb = last_rss.saturating_sub(first_rss);

    let lib_by_book: serde_json::Map<String, Value> = lib_per_book
        .into_iter()
        .map(|(k, v)| (k, summarize(&v)))
        .collect();

    let report = json!({
        "books": books,
        "files_open": summarize(&file_times),
        "files_open_per_book_ms": file_per_book,
        "library_open": summarize(&lib_times),
        "library_open_per_book": lib_by_book,
        "memory_kb": {
            "round_rss_kb": round_rss_kb,
            "peak_hwm": peak_hwm_kb,
            "retention_growth_kb": growth_kb,
        },
    });
    let pretty = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
    if let Some(path) = json_out {
        if let Some(parent) = Path::new(path)
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
        {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::write(path, format!("{pretty}\n")).map_err(|e| e.to_string())?;
    }
    writeln!(io::stdout().lock(), "{pretty}").map_err(|e| e.to_string())?;
    Ok(())
}
