//! The reading log turned into days, runs and sessions: what the activity chart and its numbers
//! show (DoD P1, P3, P4, R1). Days are the reader's own: each page carries the clock's UTC offset
//! when it was read, so a night in another time zone lands on the day it was lived.

use std::collections::BTreeMap;

use crate::activity::ShadeScale;

/// Time on one page counts up to this (P4): a book left open doesn't fill the chart.
pub const PAGE_CAP_SECS: u32 = 180;

/// A gap longer than this between pages starts a new session (R1).
pub const SESSION_GAP_SECS: i64 = 300;

/// Days shown on the chart: the past year, today included.
pub const YEAR_DAYS: i64 = 365;

const DAY_SECS: i64 = 86_400;

/// One page read: when it was shown, for how long, and what was on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageRead {
    /// Unix seconds when the page was shown.
    pub at: i64,
    /// The clock's offset from UTC then, in seconds east.
    pub offset: i32,
    pub dwell_secs: u32,
    pub words: u32,
    /// The book's identity (its content hash) and its title.
    pub book: String,
    pub title: String,
}

impl PageRead {
    /// The local day, as days since 1970-01-01.
    #[must_use]
    pub fn day(&self) -> i64 {
        local_day(self.at, self.offset)
    }
}

/// Days since 1970-01-01 on a clock `offset` seconds east of UTC.
#[must_use]
pub fn local_day(unix_secs: i64, offset: i32) -> i64 {
    (unix_secs + i64::from(offset)).div_euclid(DAY_SECS)
}

/// Day of the week, 0 for Sunday (1970-01-01 was a Thursday).
#[must_use]
pub fn weekday(day: i64) -> i64 {
    (day + 4).rem_euclid(7)
}

/// One day on the chart.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Day {
    pub day: i64,
    pub active_secs: u64,
    pub pages: u32,
    /// Titles read that day, in the order first read.
    pub titles: Vec<String>,
}

impl Day {
    /// Active minutes, rounded; any reading at all counts as at least one.
    #[must_use]
    pub fn minutes(&self) -> u32 {
        if self.active_secs == 0 {
            return 0;
        }
        u32::try_from(self.active_secs.div_ceil(60).max(1)).unwrap_or(u32::MAX)
    }
}

/// The numbers above the chart (P3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Summary {
    pub year_minutes: u32,
    /// Reading days in a row up to today, or up to yesterday while today is still to come.
    pub current_run: u32,
    pub longest_run: u32,
    /// Minutes a day, averaged over every day since your first reading day this year.
    pub daily_average: u32,
}

/// Everything the activity screen draws.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct History {
    /// Days with reading, oldest first.
    pub days: Vec<Day>,
    pub today: i64,
}

impl History {
    /// Groups pages into local days, counting at most `PAGE_CAP_SECS` a page (P4).
    #[must_use]
    pub fn new(reads: &[PageRead], today: i64) -> Self {
        let mut by_day: BTreeMap<i64, Day> = BTreeMap::new();
        for r in reads {
            let day = by_day.entry(r.day()).or_insert_with(|| Day {
                day: r.day(),
                ..Day::default()
            });
            day.active_secs += u64::from(r.dwell_secs.min(PAGE_CAP_SECS));
            day.pages += 1;
            if !day.titles.contains(&r.title) {
                day.titles.push(r.title.clone());
            }
        }
        Self {
            days: by_day.into_values().collect(),
            today,
        }
    }

    #[must_use]
    pub fn day(&self, day: i64) -> Option<&Day> {
        self.days
            .binary_search_by_key(&day, |d| d.day)
            .ok()
            .and_then(|i| self.days.get(i))
    }

    /// The chart's first day: a year ago, today included.
    #[must_use]
    pub fn first_day(&self) -> i64 {
        self.today - (YEAR_DAYS - 1)
    }

    fn year(&self) -> impl Iterator<Item = &Day> {
        let first = self.first_day();
        self.days
            .iter()
            .filter(move |d| d.day >= first && d.day <= self.today)
    }

    /// Shades from your own active days this year (P2).
    #[must_use]
    pub fn scale(&self) -> ShadeScale {
        let minutes: Vec<u32> = self.year().map(Day::minutes).collect();
        ShadeScale::from_history(&minutes)
    }

    #[must_use]
    pub fn summary(&self) -> Summary {
        let year_minutes: u32 = self.year().map(Day::minutes).sum();
        let read: Vec<i64> = self
            .days
            .iter()
            .filter(|d| d.active_secs > 0)
            .map(|d| d.day)
            .collect();
        let mut longest = 0u32;
        let mut run = 0u32;
        let mut prev: Option<i64> = None;
        for &day in &read {
            run = if prev == Some(day - 1) { run + 1 } else { 1 };
            longest = longest.max(run);
            prev = Some(day);
        }
        // The run is still alive if you read today or yesterday.
        let current_run = match read.last() {
            Some(&last) if last == self.today || last == self.today - 1 => run,
            _ => 0,
        };
        let daily_average = self.year().find(|d| d.active_secs > 0).map_or(0, |first| {
            let span = u32::try_from(self.today - first.day + 1)
                .unwrap_or(1)
                .max(1);
            year_minutes / span
        });
        Summary {
            year_minutes,
            current_run,
            longest_run: longest,
            daily_average,
        }
    }
}

/// One sitting with one book (R1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub book: String,
    /// Unix seconds; `start + offset` is the local time of day it began.
    pub start: i64,
    pub end: i64,
    pub offset: i32,
    pub active_secs: u64,
    pub pages: u32,
    pub words: u64,
}

/// Splits the log into sessions: a new one starts with another book or after a gap longer than
/// `SESSION_GAP_SECS`. Expects reads oldest first, as the log is written.
#[must_use]
pub fn sessions(reads: &[PageRead]) -> Vec<Session> {
    let mut out: Vec<Session> = Vec::new();
    for r in reads {
        let end = r.at + i64::from(r.dwell_secs);
        let active = u64::from(r.dwell_secs.min(PAGE_CAP_SECS));
        match out.last_mut() {
            Some(s) if s.book == r.book && r.at - s.end <= SESSION_GAP_SECS => {
                s.end = s.end.max(end);
                s.active_secs += active;
                s.pages += 1;
                s.words += u64::from(r.words);
            }
            _ => out.push(Session {
                book: r.book.clone(),
                start: r.at,
                end,
                offset: r.offset,
                active_secs: active,
                pages: 1,
                words: u64::from(r.words),
            }),
        }
    }
    out
}

#[cfg(test)]
mod tests;
