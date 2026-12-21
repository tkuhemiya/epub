//! Your own reading pace, and the time left it gives (DoD P5, P6).

use crate::history::{PAGE_CAP_SECS, PageRead};

/// Words a minute before there is enough of your own reading to go on (P5).
pub const FICTION_WPM: f32 = 260.0;
pub const NON_FICTION_WPM: f32 = 238.0;

/// Pages of your own needed before your pace replaces the published one.
const ENOUGH_PAGES: usize = 5;
/// Only recent pages count, so the pace follows you as you settle into a book.
const RECENT_PAGES: usize = 60;
/// A page with less text than this says little about pace.
const FEWEST_WORDS: u32 = 40;
/// Faster than this is flicking through, not reading.
const FASTEST_WPM: f32 = 900.0;
/// How much the estimate may rise in one session (P6).
const RISE: f32 = 1.10;

/// Your pace in words a minute: the median of recent pages, outliers dropped. This book's pages
/// are used when there are enough of them, otherwise every book's.
#[must_use]
pub fn words_per_minute(reads: &[PageRead], book: &str, fiction: bool) -> f32 {
    let own = recent(reads.iter().filter(|r| r.book == book));
    let speeds = if own.len() >= ENOUGH_PAGES {
        own
    } else {
        recent(reads.iter())
    };
    if speeds.len() < ENOUGH_PAGES {
        return if fiction {
            FICTION_WPM
        } else {
            NON_FICTION_WPM
        };
    }
    let middle = median(speeds.clone());
    // Pages more than three median deviations out were interrupted or skimmed.
    let spread = median(speeds.iter().map(|s| (s - middle).abs()).collect()).max(middle * 0.05);
    median(
        speeds
            .into_iter()
            .filter(|s| (s - middle).abs() <= 3.0 * spread)
            .collect(),
    )
}

fn recent<'a>(reads: impl DoubleEndedIterator<Item = &'a PageRead>) -> Vec<f32> {
    reads
        .rev()
        .filter(|r| r.words >= FEWEST_WORDS && r.dwell_secs > 0 && r.dwell_secs < PAGE_CAP_SECS)
        .map(|r| r.words as f32 * 60.0 / r.dwell_secs as f32)
        .filter(|&wpm| wpm <= FASTEST_WPM)
        .take(RECENT_PAGES)
        .collect()
}

fn median(mut v: Vec<f32>) -> f32 {
    v.sort_by(f32::total_cmp);
    match (v.get((v.len().max(1) - 1) / 2), v.get(v.len() / 2)) {
        (Some(a), Some(b)) => f32::midpoint(*a, *b),
        _ => 0.0,
    }
}

/// Keeps a time-left estimate from jumping up while you read (P6): in one session it never shows
/// more than a tenth above the least it has shown. A jump elsewhere in the book starts it afresh.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Smooth {
    least: Option<f32>,
}

impl Smooth {
    /// The minutes to show for a fresh estimate of `minutes`.
    pub fn show(&mut self, minutes: f32) -> f32 {
        let shown = self.least.map_or(minutes, |l| minutes.min(l * RISE));
        self.least = Some(self.least.map_or(shown, |l| l.min(shown)));
        shown
    }

    /// Forgets the session: the reader jumped, or opened another book.
    pub fn reset(&mut self) {
        self.least = None;
    }
}

/// Minutes to read `words` at `wpm`.
#[must_use]
pub fn minutes(words: f32, wpm: f32) -> f32 {
    words.max(0.0) / wpm.max(1.0)
}

#[cfg(test)]
mod tests {
    use super::{FICTION_WPM, NON_FICTION_WPM, Smooth, minutes, words_per_minute};
    use crate::history::PageRead;

    fn page(book: &str, words: u32, dwell_secs: u32) -> PageRead {
        PageRead {
            at: 0,
            offset: 0,
            dwell_secs,
            words,
            book: book.into(),
            title: String::new(),
        }
    }

    // DoD P5: published paces until yours is known.
    #[test]
    fn it_starts_from_the_published_pace() {
        assert!((words_per_minute(&[], "b", true) - FICTION_WPM).abs() < 1e-6);
        assert!((words_per_minute(&[], "b", false) - NON_FICTION_WPM).abs() < 1e-6);
    }

    // DoD P5: a steady 200 wpm reader is known within 10% after ten pages, whatever a couple of
    // interrupted or skipped pages say.
    #[test]
    fn ten_pages_are_enough_to_know_your_pace() {
        let mut reads: Vec<_> = (0..10)
            .map(|i| page("b", 180 + i * 5, (180 + i * 5) * 60 / 200))
            .collect();
        reads.push(page("b", 200, 170));
        reads.push(page("b", 200, 14));
        reads.push(page("b", 200, 4000));
        let wpm = words_per_minute(&reads, "b", true);
        assert!((wpm - 200.0).abs() < 20.0, "{wpm}");
    }

    // DoD P6: at most a 10% rise in a session, however the raw estimate moves.
    #[test]
    fn the_estimate_never_jumps_up() {
        let mut s = Smooth::default();
        assert!((s.show(60.0) - 60.0).abs() < 1e-6);
        assert!((s.show(90.0) - 66.0).abs() < 1e-3);
        assert!(
            (s.show(90.0) - 66.0).abs() < 1e-3,
            "it doesn't creep up either"
        );
        assert!((s.show(40.0) - 40.0).abs() < 1e-6);
        s.reset();
        assert!((s.show(90.0) - 90.0).abs() < 1e-6);
        assert!((minutes(520.0, 260.0) - 2.0).abs() < 1e-6);
    }
}
