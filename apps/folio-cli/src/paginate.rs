//! Paginates every chapter of every book with Rune's text engine at S24 FE size and checks
//! the page invariants (DoD N1, N3): every line on exactly one page, nothing past the bottom
//! unless a single line or image is taller than the page, and relayout gives the same pages.
//! Justified, it also checks word spacing (T7): the 95th-percentile space is at most twice a
//! normal one, with words hyphenated as the book's language allows (T8).

use std::io::{self, Write};
use std::time::Instant;

use folio_core::{Align, Face};
use folio_layout::{English, ItemKind, Layout, Measure, paginate};
use folio_ui::{RuneMeasure, State, measuring_fonts};

use crate::corpus::{books, chapter};

pub(crate) fn run(dir: &str, face: Option<&str>, justified: bool) -> Result<(), String> {
    let _fonts = measuring_fonts();
    let mut state = State::default();
    if let Some(id) = face {
        state.look.typography.face = Face::ALL
            .into_iter()
            .find(|f| f.id() == id)
            .ok_or_else(|| format!("no face {id}"))?;
    }
    if justified {
        state.look.typography.align = Align::Justify;
    }
    let mut settings = state.page_settings(412.0, 892.0, 0.0, 0.0, false);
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
        settings.language = English::from_tag(book.package().metadata.language.as_deref());
        for i in 0..book.package().spine_len() {
            let Ok(ch) = chapter(&mut book, i) else {
                continue;
            };
            let layout = paginate(
                &ch,
                &settings,
                &mut RuneMeasure::new(settings.typography.face),
                &none,
            );
            book_pages += layout.pages.len();
            if justified {
                gaps.extend(spaces(
                    &layout,
                    &mut RuneMeasure::new(settings.typography.face),
                ));
            }
            for issue in check(&layout) {
                problems += 1;
                writeln!(out, "FAIL {name} #{i}: {issue}").map_err(|e| e.to_string())?;
            }
            if i % 7 == 0
                && paginate(
                    &ch,
                    &settings,
                    &mut RuneMeasure::new(settings.typography.face),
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
    let mut seen: Vec<Vec<u8>> = layout.runs.iter().map(|r| vec![0; r.lines.len()]).collect();
    for (p, page) in layout.pages.iter().enumerate() {
        for item in &page.items {
            if let ItemKind::Text { run, first, last } = item.kind
                && let Some(counts) = seen.get_mut(run)
            {
                for n in counts.iter_mut().take(last).skip(first) {
                    *n = n.saturating_add(1);
                }
            }
        }
        let bottom = page
            .items
            .iter()
            .map(|i| i.y + i.height)
            .fold(0.0, f32::max);
        // One thing taller than the page has nowhere better to go.
        if bottom > height + 0.5 && page.items.iter().any(|i| i.y > 0.0) {
            issues.push(format!("page {p} overflows: {bottom:.1} > {height:.1}"));
        }
        if p > 0
            && layout
                .pages
                .get(p - 1)
                .is_some_and(|b| b.start >= page.start)
        {
            issues.push(format!("page {p} doesn't start after the page before it"));
        }
    }
    for (run, counts) in layout.runs.iter().zip(&seen) {
        if let Some((line, times)) = counts.iter().enumerate().find(|&(_, &n)| n != 1) {
            issues.push(format!(
                "block {} line {line} shown {times} times",
                run.block
            ));
        }
    }
    issues
}

/// Each space on the justified lines of `layout`, as a multiple of a normal space.
fn spaces(layout: &Layout, measure: &mut dyn Measure) -> Vec<f32> {
    let mut out = Vec::new();
    for run in &layout.runs {
        let p = &run.paragraph;
        let Some(at) = p.text.find(' ') else { continue };
        let space = measure.width(p, at..at + 1);
        if space <= 0.0 || p.align != folio_doc::TextAlign::Justify {
            continue;
        }
        for line in run.lines.iter().take(run.lines.len().saturating_sub(1)) {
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
