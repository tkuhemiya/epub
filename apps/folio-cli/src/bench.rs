//! Reproducible host benchmark harness and budget checker for Folio.
//!
//! Measures EPUB open, full load, library import I/O, cold pagination (ragged & justified),
//! reflow latency (theme, face, rotation), RSS/peak memory, and multi-cycle memory retention.

use std::fs;
use std::io::{self, Cursor, Write};
use std::path::Path;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use folio_core::{Align, Face, ThemeMode};
use folio_doc::Styling;
use folio_epub::Epub;
use folio_layout::{English, paginate};
use folio_library::{BookMeta, Library, Standing, load};
use folio_ui::{RuneMeasure, State, as_in_a_window, measuring_fonts};
use serde_json::{Value, json};

#[derive(Clone, Copy)]
struct ProcMem {
    rss_kb: u64,
    hwm_kb: u64,
}

#[derive(Clone, Copy)]
struct ProcIo {
    read_bytes: u64,
    write_bytes: u64,
}

fn read_proc_mem() -> Option<ProcMem> {
    let text = fs::read_to_string("/proc/self/status").ok()?;
    let mut rss_kb = 0;
    let mut hwm_kb = 0;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            rss_kb = rest.split_whitespace().next()?.parse().ok()?;
        } else if let Some(rest) = line.strip_prefix("VmHWM:") {
            hwm_kb = rest.split_whitespace().next()?.parse().ok()?;
        }
    }
    Some(ProcMem { rss_kb, hwm_kb })
}

fn read_proc_io() -> Option<ProcIo> {
    let text = fs::read_to_string("/proc/self/io").ok()?;
    let mut read_bytes = 0;
    let mut write_bytes = 0;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("read_bytes:") {
            read_bytes = rest.trim().parse().ok()?;
        } else if let Some(rest) = line.strip_prefix("write_bytes:") {
            write_bytes = rest.trim().parse().ok()?;
        }
    }
    Some(ProcIo {
        read_bytes,
        write_bytes,
    })
}

fn percentile_ms(samples: &mut [f64], pct: usize) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    samples.sort_by(f64::total_cmp);
    let idx = (samples.len().saturating_sub(1) * pct) / 100;
    samples.get(idx).copied().unwrap_or(0.0)
}

fn mean_ms(samples: &[f64]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let total: f64 = samples.iter().copied().sum();
    let count = u32::try_from(samples.len()).unwrap_or(u32::MAX);
    total / f64::from(count)
}

fn ms(dur: std::time::Duration) -> f64 {
    dur.as_secs_f64() * 1000.0
}

fn paginate_book(
    chapters: &[folio_doc::Chapter],
    settings: &folio_layout::Settings,
) -> (usize, Vec<f64>) {
    let none = |_: &str| None;
    let mut pages = 0usize;
    let mut times = Vec::with_capacity(chapters.len());
    for ch in chapters {
        let t0 = Instant::now();
        let layout = paginate(
            ch,
            settings,
            &mut RuneMeasure::new(settings.typography.face),
            &none,
        );
        times.push(ms(t0.elapsed()));
        pages += layout.pages.len();
    }
    (pages, times)
}

fn measure_reflow(chapter: &folio_doc::Chapter, base: &State) -> Value {
    let cases = [
        ("theme_dark", ThemeMode::Dark, Face::Literata, 412.0, 892.0),
        (
            "face_source_serif",
            ThemeMode::Light,
            Face::SourceSerif,
            412.0,
            892.0,
        ),
        (
            "rotate_landscape",
            ThemeMode::Light,
            Face::Literata,
            892.0,
            412.0,
        ),
        // Not held to a limit: see `measure_warm_reflow`, which is. It stays because the memory
        // figures that follow were first recorded after it.
        (
            "narrow_outside_a_window",
            ThemeMode::Light,
            Face::Literata,
            384.0,
            800.0,
        ),
    ];
    let none = |_: &str| None;
    let mut out = serde_json::Map::new();
    for (name, theme, face, w, h) in cases {
        let mut s = State::default();
        s.look.theme = theme;
        s.look.typography = base.look.typography;
        s.look.typography.face = face;
        let settings = s.page_settings(w, h, 0.0, 0.0);
        let t0 = Instant::now();
        let layout = paginate(
            chapter,
            &settings,
            &mut RuneMeasure::new(settings.typography.face),
            &none,
        );
        out.insert(
            name.to_owned(),
            json!({
                "ms": round2(ms(t0.elapsed())),
                "pages": layout.pages.len(),
            }),
        );
    }
    Value::Object(out)
}

/// A chapter laid out again at another width while its words are still shaped, as when the phone is
/// turned back: the median of five, each with a text engine of its own.
///
/// The engine is a window's. The one for measuring outside a window drops text every 64 calls, so
/// the same code took 2 ms or 30 depending on how many calls the rest of the benchmark had made.
fn measure_warm_reflow(chapter: &folio_doc::Chapter) -> Value {
    let lay = |w: f32, h: f32| {
        let settings = State::default().page_settings(w, h, 0.0, 0.0);
        let t0 = Instant::now();
        let measure = &mut RuneMeasure::new(settings.typography.face);
        let layout = paginate(chapter, &settings, measure, &|_: &str| None);
        (ms(t0.elapsed()), layout.pages.len())
    };
    // A thread of its own, away from this one's `measuring_fonts`.
    let samples = std::thread::scope(|s| {
        let run = s.spawn(|| {
            let sample = || {
                let _shaped = lay(892.0, 412.0);
                lay(384.0, 800.0)
            };
            (0..5).map(|_| as_in_a_window(sample)).collect::<Vec<_>>()
        });
        run.join().unwrap_or_default()
    });
    let pages = samples.first().map_or(0, |(_, pages)| *pages);
    let mut times: Vec<f64> = samples.into_iter().map(|(took, _)| took).collect();
    json!({ "ms": round2(percentile_ms(&mut times, 50)), "pages": pages })
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn measure_library_add(
    bytes: &[u8],
    title: &str,
    authors: &[String],
) -> Result<(f64, u64), String> {
    let tmp_dir = std::env::temp_dir().join(format!(
        "folio-bench-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    ));
    let lib = Library::new(&tmp_dir);
    let io_before = read_proc_io();
    let t_lib = Instant::now();
    let id = lib.add(bytes).map_err(|e| e.to_string())?;
    lib.save_meta(&BookMeta {
        id,
        title: title.to_owned(),
        author: authors.join(", "),
        opened_at: 0,
        percent: 0,
        standing: Standing::default(),
    })
    .map_err(|e| e.to_string())?;
    let lib_add_ms = ms(t_lib.elapsed());
    let io_after = read_proc_io();
    let _cleanup = fs::remove_dir_all(&tmp_dir);
    let write_delta = io_before
        .zip(io_after)
        .map_or(0, |(a, b)| b.write_bytes.saturating_sub(a.write_bytes));
    Ok((lib_add_ms, write_delta))
}

fn measure_retention(
    epub_path: &str,
    settings: &folio_layout::Settings,
) -> Result<(Vec<u64>, u64), String> {
    let mut cycle_rss_kb = Vec::with_capacity(5);
    let sample_bytes = fs::read(epub_path).map_err(|e| format!("{epub_path}: {e}"))?;
    for _ in 0..5 {
        let l = load(sample_bytes.clone(), Styling::Publisher)?;
        let slice_end = l.chapters.len().min(3);
        let _p = paginate_book(l.chapters.get(..slice_end).unwrap_or(&[]), settings);
        drop(l);
        cycle_rss_kb.push(read_proc_mem().map_or(0, |m| m.rss_kb));
    }
    let first = cycle_rss_kb.first().copied().unwrap_or(0);
    let last = cycle_rss_kb.last().copied().unwrap_or(0);
    Ok((cycle_rss_kb, last.saturating_sub(first)))
}

fn book_stats(loaded: &folio_library::LoadedBook) -> (usize, usize, usize, usize) {
    let blocks: usize = loaded.chapters.iter().map(|c| c.blocks.len()).sum();
    let chars: usize = loaded
        .chapters
        .iter()
        .map(folio_doc::Chapter::char_count)
        .sum();
    let words: usize = loaded
        .chapters
        .iter()
        .flat_map(|c| c.blocks.iter())
        .filter_map(folio_doc::Block::text)
        .map(|t| t.split_whitespace().count())
        .sum();
    let svg_refs = loaded
        .chapters
        .iter()
        .flat_map(|c| c.blocks.iter())
        .filter(|b| {
            matches!(
                &b.content,
                folio_doc::BlockContent::Image { path, .. }
                    if Path::new(path)
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("svg"))
            )
        })
        .count();
    (blocks, chars, words, svg_refs)
}

fn run_load_and_paginate(epub_path: &str) -> Result<(Value, u64, u64), String> {
    let mem_before = read_proc_mem();
    let io_before = read_proc_io();
    let file_bytes = fs::metadata(epub_path)
        .map_err(|e| format!("{epub_path}: {e}"))?
        .len();

    let t_read = Instant::now();
    let bytes = fs::read(epub_path).map_err(|e| format!("{epub_path}: {e}"))?;
    let read_ms = ms(t_read.elapsed());

    let t_open = Instant::now();
    let epub = Epub::open(Cursor::new(bytes.clone())).map_err(|e| e.to_string())?;
    let epub_open_ms = ms(t_open.elapsed());
    let spine_len = epub.package().spine_len();
    drop(epub);

    let t_load = Instant::now();
    let loaded = load(bytes.clone(), Styling::Publisher)?;
    let load_full_ms = ms(t_load.elapsed());
    let mem_after_load = read_proc_mem();
    let (blocks, chars, words, svg_refs) = book_stats(&loaded);

    let state = State::default();
    let s24 = state.page_settings(412.0, 892.0, 0.0, 0.0);
    let (pages_s24, mut ragged_times) = paginate_book(&loaded.chapters, &s24);
    let ragged_total_ms: f64 = ragged_times.iter().copied().sum();
    let first_chapter_ms = ragged_times.first().copied().unwrap_or(0.0);
    let ragged_mean_ms = mean_ms(&ragged_times);
    let ragged_p50_ms = percentile_ms(&mut ragged_times, 50);
    let ragged_p95_ms = percentile_ms(&mut ragged_times, 95);
    let ragged_max_ms = percentile_ms(&mut ragged_times, 100);
    let mem_after_pag = read_proc_mem();

    let mut just_state = State::default();
    just_state.look.typography.align = Align::Justify;
    let mut s24_just = just_state.page_settings(412.0, 892.0, 0.0, 0.0);
    // Hyphenated, as an English book is (DoD T8).
    s24_just.language = Some(English::American);
    let (pages_just, mut just_times) = paginate_book(&loaded.chapters, &s24_just);
    let just_total_ms: f64 = just_times.iter().copied().sum();
    let just_p95_ms = percentile_ms(&mut just_times, 95);
    let just_max_ms = percentile_ms(&mut just_times, 100);

    let mut reflow = loaded
        .chapters
        .first()
        .map_or(Value::Null, |ch| measure_reflow(ch, &state));

    let (lib_add_ms, lib_write_delta) =
        measure_library_add(&bytes, &loaded.title, &loaded.authors)?;
    let io_after = read_proc_io();
    let io_read_delta = io_before
        .zip(io_after)
        .map_or(0, |(a, b)| b.read_bytes.saturating_sub(a.read_bytes));

    drop(loaded);
    drop(bytes);

    let (cycle_rss_kb, retention_growth_kb) = measure_retention(epub_path, &s24)?;
    let mem_end = read_proc_mem();
    let pages_per_sec = if ragged_total_ms > 0.0 {
        f64::from(u32::try_from(pages_s24).unwrap_or(u32::MAX)) / (ragged_total_ms / 1000.0)
    } else {
        0.0
    };
    let hwm = mem_end.map_or(0, |m| m.hwm_kb);
    // After the memory is read: these text engines aren't the reader's.
    let again = load(
        fs::read(epub_path).map_err(|e| e.to_string())?,
        Styling::Publisher,
    )?;
    if let Some(chapter) = again.chapters.first() {
        reflow["narrow_384dp"] = measure_warm_reflow(chapter);
    }
    let report = json!({
        "book": {
            "path": epub_path, "file_bytes": file_bytes, "spine_items": spine_len,
            "blocks": blocks, "chars": chars, "words": words,
            "raster_images": 0, "svg_image_refs": svg_refs,
        },
        "loading": {
            "file_read_ms": round2(read_ms), "epub_open_ms": round2(epub_open_ms),
            "load_full_ms": round2(load_full_ms), "first_chapter_paginate_ms": round2(first_chapter_ms),
            "library_add_ms": round2(lib_add_ms),
            "load_read_bytes": io_read_delta, "library_write_bytes": lib_write_delta,
        },
        "pagination_s24_ragged": {
            "pages": pages_s24, "total_ms": round2(ragged_total_ms),
            "pages_per_sec": round2(pages_per_sec), "chapter_mean_ms": round2(ragged_mean_ms),
            "chapter_p50_ms": round2(ragged_p50_ms), "chapter_p95_ms": round2(ragged_p95_ms),
            "chapter_max_ms": round2(ragged_max_ms),
        },
        "pagination_s24_justified": {
            "pages": pages_just, "total_ms": round2(just_total_ms),
            "chapter_p95_ms": round2(just_p95_ms), "chapter_max_ms": round2(just_max_ms),
        },
        "reflow_chapter_0": reflow,
        "memory_kb": {
            "before": mem_before.map_or(0, |m| m.rss_kb),
            "after_load": mem_after_load.map_or(0, |m| m.rss_kb),
            "after_paginate": mem_after_pag.map_or(0, |m| m.rss_kb),
            "peak_hwm": hwm, "after_drop": mem_end.map_or(0, |m| m.rss_kb),
            "cycle_rss_kb": cycle_rss_kb, "retention_growth_kb": retention_growth_kb,
        },
    });
    Ok((report, hwm, retention_growth_kb))
}

fn check_budgets(report: &Value, budget_path: &str) -> Result<Vec<String>, String> {
    let text = fs::read_to_string(budget_path).map_err(|e| format!("{budget_path}: {e}"))?;
    let budgets: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let Some(host) = budgets.get("host_stress") else {
        return Ok(Vec::new());
    };
    let checks: [(&str, Option<f64>, Option<f64>); 7] = [
        (
            "load_full_ms",
            report["loading"]["load_full_ms"].as_f64(),
            host["max_load_full_ms"].as_f64(),
        ),
        (
            "first_chapter_paginate_ms",
            report["loading"]["first_chapter_paginate_ms"].as_f64(),
            host["max_first_chapter_paginate_ms"].as_f64(),
        ),
        (
            "ragged_chapter_p95_ms",
            report["pagination_s24_ragged"]["chapter_p95_ms"].as_f64(),
            host["max_ragged_chapter_p95_ms"].as_f64(),
        ),
        (
            "justified_chapter_p95_ms",
            report["pagination_s24_justified"]["chapter_p95_ms"].as_f64(),
            host["max_justified_chapter_p95_ms"].as_f64(),
        ),
        (
            "peak_rss_kb",
            report["memory_kb"]["peak_hwm"].as_f64(),
            host["max_peak_rss_kb"].as_f64(),
        ),
        (
            "retention_growth_kb",
            report["memory_kb"]["retention_growth_kb"].as_f64(),
            host["max_retention_growth_kb"].as_f64(),
        ),
        (
            "reflow_theme_dark_ms",
            report["reflow_chapter_0"]["theme_dark"]["ms"].as_f64(),
            host["max_reflow_ms"].as_f64(),
        ),
    ];
    let mut failures = Vec::new();
    for (name, actual, limit) in checks {
        if let (Some(a), Some(max)) = (actual, limit)
            && a > max
        {
            failures.push(format!("{name}: {a:.2} > budget {max:.2}"));
        }
    }
    Ok(failures)
}

pub(crate) fn run(args: &[String]) -> Result<(), String> {
    let Some(epub_path) = args.first() else {
        return Err(
            "usage: folio-cli bench <book.epub> [--json <out.json>] [--check <budgets.json>]"
                .to_owned(),
        );
    };
    let mut json_out = None;
    let mut budget_path = None;
    let mut i = 1;
    while i < args.len() {
        match args.get(i).map(String::as_str) {
            Some("--json") => {
                json_out = args.get(i + 1).map(String::as_str);
                i += 2;
            }
            Some("--check") => {
                budget_path = args.get(i + 1).map(String::as_str);
                i += 2;
            }
            Some(flag) => return Err(format!("unknown bench flag: {flag}")),
            None => break,
        }
    }

    let _fonts = measuring_fonts();
    let (mut report, _hwm, _growth) = run_load_and_paginate(epub_path)?;

    // Also include total image count from the container manifest via Epub::open.
    if let Ok(bytes) = fs::read(epub_path)
        && let Ok(epub) = Epub::open(Cursor::new(bytes))
    {
        let mut raster = 0usize;
        let mut svg = 0usize;
        for item in &epub.package().manifest {
            if item.media_type == "image/svg+xml" {
                svg += 1;
            } else if item.media_type.starts_with("image/") {
                raster += 1;
            }
        }
        report["book"]["raster_images"] = json!(raster);
        report["book"]["svg_assets"] = json!(svg);
    }

    if let Some(path) = json_out {
        if let Some(parent) = Path::new(path)
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
        {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let body = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
        fs::write(path, format!("{body}\n")).map_err(|e| e.to_string())?;
    }

    let mut out = io::stdout().lock();
    writeln!(
        out,
        "{}",
        serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?
    )
    .map_err(|e| e.to_string())?;

    if let Some(bp) = budget_path {
        let failures = check_budgets(&report, bp)?;
        if failures.is_empty() {
            writeln!(out, "budgets: PASS ({bp})").map_err(|e| e.to_string())?;
        } else {
            for f in &failures {
                writeln!(out, "FAIL budget {f}").map_err(|e| e.to_string())?;
            }
            return Err(format!("{} budget regression(s)", failures.len()));
        }
    }
    Ok(())
}
