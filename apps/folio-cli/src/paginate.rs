//! Paginates every chapter of every book with Rune's text engine at S24 FE size and checks
//! the page invariants (DoD N1, N3): every line on exactly one page, nothing past the bottom
//! unless a single line or image is taller than the page, and relayout gives the same pages.
//! Justified, it also checks word spacing (T7): the 95th-percentile space is at most twice a
//! normal one.

use std::io::{self, Write};
use std::time::Instant;

use folio_core::{Align, Face};
use folio_layout::{ItemKind, Layout, Measure, paginate};
use folio_ui::{RuneMeasure, State, measuring_fonts};

use crate::corpus::{books, chapter};

pub(crate) fn run(dir: &str, face: Option<&str>, justified: bool) -> Result<(), String> {
    let _fonts = measuring_fonts();
    let mut state = State::default();
    if let Some(id) = face {
        state.typography.face = Face::ALL
            .into_iter()
            .find(|f| f.id() == id)
            .ok_or_else(|| format!("no face {id}"))?;
    }
    if justified {
        state.typography.align = Align::Justify;
    }
    let settings = state.page_settings(412.0, 892.0, 0.0, 0.0, false);
    let mut gaps = Vec::new();
    let none = |_: &str| None;
    let mut out = io::stdout().lock();
    let (mut problems, mut pages) = (0usize, 0usize);
    for (name, book) in books(dir)? {
        let Ok(mut book) = book else {
            problems += 1;
            writeln!(out, "FAIL {name}: can't open").map_err(|e| e.to_string())?;
            continue;
        };
        let started = Instant::now();
        let mut book_pages = 0;
        for i in 0..book.package().spine_len() {
            let Ok(ch) = chapter(&mut book, i) else {
                continue;
            };
            let layout = paginate(
                &ch,
                &settings,
                &mut RuneMeasure(settings.typography.face),
                &none,
            );
            book_pages += layout.pages.len();
            if justified {
                gaps.extend(spaces(&layout, &mut RuneMeasure(settings.typography.face)));
            }
            for issue in check(&layout) {
                problems += 1;
                writeln!(out, "FAIL {name} #{i}: {issue}").map_err(|e| e.to_string())?;
            }
            if i % 7 == 0
                && paginate(
                    &ch,
                    &settings,
                    &mut RuneMeasure(settings.typography.face),
                    &none,
                ) != layout
            {
                problems += 1;
                writeln!(out, "FAIL {name} #{i}: relayout differs").map_err(|e| e.to_string())?;
            }
        }
        pages += book_pages;
        let ms = started.elapsed().as_millis();
        writeln!(out, "ok   {name}: {book_pages} pages, {ms} ms").map_err(|e| e.to_string())?;
    }
    if justified {
        gaps.sort_by(f32::total_cmp);
        let p95 = gaps.get(gaps.len() * 95 / 100).copied().unwrap_or(1.0);
        writeln!(
            out,
            "T7: {} spaces, 95th percentile {p95:.2}x normal",
            gaps.len()
        )
        .map_err(|e| e.to_string())?;
        if p95 > 2.0 {
            problems += 1;
            writeln!(out, "FAIL T7: 95th percentile space over 2x").map_err(|e| e.to_string())?;
        }
    }
    writeln!(out, "{pages} pages, {problems} problems").map_err(|e| e.to_string())?;
    if problems == 0 {
        Ok(())
    } else {
        Err(format!("{problems} problems"))
    }
}

fn check(layout: &Layout) -> Vec<String> {
    let mut issues = Vec::new();
    let height = layout.settings.column_height();
    let mut seen: Vec<Vec<u8>> = layout.lines.iter().map(|l| vec![0; l.len()]).collect();
    for (p, page) in layout.pages.iter().enumerate() {
        for item in &page.items {
            if let ItemKind::Text { first, last } = item.kind
                && let Some(counts) = seen.get_mut(item.block)
            {
                for n in counts.iter_mut().take(last).skip(first) {
                    *n = n.saturating_add(1);
                }
            }
        }
        let bottom = page.items.last().map_or(0.0, |i| i.y + i.height);
        let forced = page.items.len() == 1;
        if bottom > height + 0.5 && !forced {
            issues.push(format!("page {p} overflows: {bottom:.1} > {height:.1}"));
        }
    }
    for (block, counts) in seen.iter().enumerate() {
        if let Some(line) = counts.iter().position(|&n| n != 1) {
            issues.push(format!(
                "block {block} line {line} shown {} times",
                counts[line]
            ));
        }
    }
    issues
}

/// Each space on the justified lines of `layout`, as a multiple of a normal space.
fn spaces(layout: &Layout, measure: &mut dyn Measure) -> Vec<f32> {
    let mut out = Vec::new();
    for (p, lines) in layout.paragraphs.iter().zip(&layout.lines) {
        let Some(p) = p else { continue };
        let Some(at) = p.text.find(' ') else { continue };
        let space = measure.width(p, at..at + 1);
        if space <= 0.0 || p.align != folio_doc::TextAlign::Justify {
            continue;
        }
        for line in lines.iter().take(lines.len().saturating_sub(1)) {
            let text = p
                .text
                .get(line.range.clone())
                .unwrap_or_default()
                .trim_end();
            let ratio = (space + line.spacing) / space;
            out.extend(std::iter::repeat_n(ratio, text.matches(' ').count()));
        }
    }
    out
}
