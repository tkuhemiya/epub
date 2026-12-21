use super::{History, PAGE_CAP_SECS, PageRead, local_day, sessions, weekday};

const DAY: i64 = 86_400;

fn read(day: i64, secs_into_day: i64, dwell: u32, book: &str) -> PageRead {
    PageRead {
        at: day * DAY + secs_into_day,
        offset: 0,
        dwell_secs: dwell,
        words: 250,
        book: book.to_owned(),
        title: format!("Title {book}"),
    }
}

// DoD P1: a page read late in the evening counts on the reader's own day, not UTC's.
#[test]
fn pages_land_on_the_local_day() {
    // 23:30 in Colombo (UTC+5:30) is 18:00 UTC the same day; 01:00 there is the previous UTC day.
    let colombo = 19_800;
    assert_eq!(local_day(10 * DAY + 18 * 3600, colombo), 10);
    assert_eq!(local_day(10 * DAY + 20 * 3600, colombo), 11);
    assert_eq!(local_day(10 * DAY - 3600, -5 * 3600), 9);
}

#[test]
fn weekdays_count_from_sunday() {
    assert_eq!(weekday(0), 4, "1970-01-01 was a Thursday");
    assert_eq!(weekday(3), 0, "1970-01-04 was a Sunday");
    assert_eq!(weekday(-1), 3);
}

// DoD P4: a page left open 20 minutes counts 3.
#[test]
fn a_page_left_open_counts_three_minutes() {
    let h = History::new(&[read(100, 0, 20 * 60, "a")], 100);
    assert_eq!(h.days[0].active_secs, u64::from(PAGE_CAP_SECS));
    assert_eq!(h.days[0].minutes(), 3);
}

// DoD P1: tapping a day shows minutes, pages and which books.
#[test]
fn a_day_totals_minutes_pages_and_titles() {
    let reads = [
        read(100, 0, 90, "a"),
        read(100, 90, 90, "a"),
        read(100, 4000, 60, "b"),
        read(101, 0, 30, "a"),
    ];
    let h = History::new(&reads, 101);
    let d = h.day(100).unwrap();
    assert_eq!((d.minutes(), d.pages), (4, 3));
    assert_eq!(d.titles, ["Title a", "Title b"]);
    assert_eq!(
        h.day(101).unwrap().minutes(),
        1,
        "half a minute still shows as a day read"
    );
    assert!(h.day(99).is_none());
}

// DoD P3: runs, total and daily average match the log.
#[test]
fn runs_total_and_average_match_the_log() {
    // Read days 10, 11, 12, then 20, 21; today is 22 (nothing yet today).
    let reads: Vec<PageRead> = [10, 11, 12, 20, 21]
        .iter()
        .map(|&d| read(d, 0, 120, "a"))
        .collect();
    let s = History::new(&reads, 22).summary();
    assert_eq!(s.year_minutes, 10);
    assert_eq!(s.longest_run, 3);
    assert_eq!(s.current_run, 2, "a run is still alive the day after");
    assert_eq!(
        s.daily_average,
        10 / 13,
        "averaged over every day since day 10"
    );
    let broken = History::new(&reads, 23).summary();
    assert_eq!(
        broken.current_run, 0,
        "two days without reading ends the run"
    );
}

#[test]
fn the_year_leaves_out_older_days() {
    let reads = [read(0, 0, 120, "a"), read(400, 0, 120, "a")];
    let s = History::new(&reads, 400).summary();
    assert_eq!(s.year_minutes, 2);
}

// DoD R1: sessions split by book and by a pause of more than five minutes.
#[test]
fn sessions_split_on_a_new_book_or_a_long_pause() {
    let reads = [
        read(5, 0, 60, "a"),
        read(5, 60, 60, "a"),
        read(5, 120 + 200, 60, "a"),
        read(5, 380 + 301, 60, "a"),
        read(5, 800, 60, "b"),
    ];
    let s = sessions(&reads);
    assert_eq!(s.len(), 3);
    assert_eq!((s[0].pages, s[0].words, s[0].active_secs), (3, 750, 180));
    assert_eq!(s[0].end - s[0].start, 380);
    assert_eq!(s[2].book, "b");
}
