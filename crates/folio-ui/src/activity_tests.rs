//! The reading activity screen and the page log behind it, headless at S24 FE size.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::rc::Rc;

use folio_core::{History, Look, PageRead, ThemeMode};
use folio_doc::{Styling, parse_chapter};
use rune::{BackGestureEvent, Env, Runtime};

use crate::{Book, PageSeen, Shelf, Spot, State, view};

const TODAY: i64 = 20_000;

#[derive(Debug, Default)]
struct Log {
    reads: RefCell<Vec<(String, String, u32)>>,
    history: Option<History>,
}

impl Shelf for Log {
    fn save_spot(&self, _book: &str, _spot: Spot) {}
    fn page_read(&self, page: &PageSeen) {
        self.reads
            .borrow_mut()
            .push((page.book.clone(), page.title.clone(), page.words));
    }
    fn history(&self) -> Option<History> {
        self.history.clone()
    }
}

fn read(day: i64, dwell: u32, title: &str) -> PageRead {
    PageRead {
        at: day * 86_400 + 3600,
        offset: 0,
        dwell_secs: dwell,
        words: 250,
        book: title.to_lowercase(),
        title: title.to_owned(),
    }
}

fn book() -> Book {
    let mut body = String::from("<h2>One</h2>");
    for i in 0..40 {
        write!(
            body,
            "<p>Paragraph {i}. It was a dark and stormy night; the rain fell in torrents.</p>"
        )
        .unwrap();
    }
    let xhtml = format!(r#"<html xmlns="http://www.w3.org/1999/xhtml"><body>{body}</body></html>"#);
    let chapter = parse_chapter(&xhtml, "c.xhtml", Styling::Publisher, &mut |_| None).unwrap();
    Book::new(
        "book-id".into(),
        "A Test".into(),
        vec![chapter],
        HashMap::new(),
    )
}

fn runtime(log: Rc<Log>) -> Runtime<State> {
    let state = State {
        look: Look {
            theme: ThemeMode::Light,
            ..Look::default()
        },
        book: Some(book()),
        shelf: Some(log),
        ..State::default()
    };
    let mut rt = Runtime::new(
        state,
        view,
        (412.0, 892.0),
        Env {
            system_dark: false,
            scale: 2.625,
        },
    );
    rt.frame(0.0);
    rt
}

fn tap(rt: &mut Runtime<State>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key} on screen"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.016);
    rt.frame(0.3);
}

// DoD P1: the menu opens the year; tapping a day shows its minutes, pages and books.
#[test]
fn tapping_a_day_shows_its_minutes_pages_and_books() {
    let history = History::new(
        &[
            read(TODAY - 3, 90, "Frankenstein"),
            read(TODAY - 3, 120, "Frankenstein"),
            read(TODAY - 3, 60, "Alice"),
            read(TODAY - 1, 600, "Alice"),
        ],
        TODAY,
    );
    let log = Rc::new(Log {
        history: Some(history),
        ..Log::default()
    });
    let mut rt = runtime(log);
    tap(&mut rt, "reader");
    assert!(rt.state.menu, "a centre tap opens the menu");
    tap(&mut rt, "open-activity");
    assert!(
        rt.find("activity").is_some(),
        "activity screen did not open"
    );
    assert!(
        rt.find(&format!("day-{TODAY}")).is_some(),
        "today missing from the chart"
    );
    assert!(
        rt.find(&format!("day-{}", TODAY - 365)).is_none(),
        "the chart shows more than a year"
    );

    tap(&mut rt, &format!("day-{}", TODAY - 3));
    let a = rt.state.activity.as_ref().unwrap();
    assert_eq!(a.selected, Some(TODAY - 3));
    let line = a.detail();
    assert!(
        line.ends_with("· 5 min · 3 pages · Frankenstein, Alice"),
        "{line}"
    );

    tap(&mut rt, &format!("day-{}", TODAY - 2));
    assert!(
        rt.state
            .activity
            .as_ref()
            .unwrap()
            .detail()
            .ends_with("· No reading")
    );

    tap(&mut rt, "activity-done");
    assert!(rt.state.activity.is_none());
    assert!(
        rt.find("reader").is_some(),
        "Done should return to the book"
    );
}

#[test]
fn the_day_detail_wraps_and_the_back_button_is_48dp() {
    let history = History::new(
        &[
            read(TODAY - 3, 90, "Frankenstein"),
            read(TODAY - 3, 120, "Middlemarch"),
            read(TODAY - 3, 60, "Alice's Adventures in Wonderland"),
        ],
        TODAY,
    );
    let log = Rc::new(Log {
        history: Some(history),
        ..Log::default()
    });
    let mut rt = runtime(log);
    tap(&mut rt, "reader");
    tap(&mut rt, "open-activity");
    tap(&mut rt, &format!("day-{}", TODAY - 3));
    let back = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("activity-done"))
        .unwrap();
    assert!(back.rect[3] >= 48.0, "back is {} dp", back.rect[3]);
    assert_eq!(back.role, "button");
    let books = rt
        .elements()
        .into_iter()
        .find(|e| {
            e.text
                .as_deref()
                .is_some_and(|t| t.contains("Frankenstein") && t.contains("Middlemarch"))
        })
        .expect("day-detail book list");
    assert!(books.wrap, "day-detail book list should wrap long titles");
}

// DoD R1: every page turned away from is logged with its book, title and words.
#[test]
fn turning_a_page_logs_the_page_just_read() {
    let log = Rc::new(Log::default());
    let mut rt = runtime(Rc::clone(&log));
    let (w, h) = (412.0, 892.0);
    rt.pointer_down(w * 0.9, h * 0.5);
    rt.pointer_up(w * 0.9, h * 0.5);
    rt.frame(0.016);
    let reads = log.reads.borrow();
    assert_eq!(reads.len(), 1);
    let (book, title, words) = &reads[0];
    assert_eq!((book.as_str(), title.as_str()), ("book-id", "A Test"));
    assert!(*words > 50, "a full page holds more than {words} words");
}

// DoD I1, P1, L8: Back closes overlays, then returns to the home library, then exits.
#[test]
fn back_closes_overlays_before_leaving_the_app() {
    let log = Rc::new(Log::default());
    let mut rt = runtime(log);
    tap(&mut rt, "reader");
    assert!(rt.state.menu);
    assert!(rt.back_gesture(BackGestureEvent::Committed));
    rt.frame(0.016);
    assert!(!rt.state.menu, "Back closes the reading menu");
    assert!(rt.state.book.is_some(), "Back keeps the book open");

    tap(&mut rt, "reader");
    tap(&mut rt, "open-activity");
    assert!(rt.state.activity.is_some());
    assert!(rt.back_gesture(BackGestureEvent::Committed));
    rt.frame(0.016);
    assert!(rt.state.activity.is_none(), "Back closes Reading activity");
    assert!(rt.state.book.is_some(), "Back returns to the book");

    assert!(rt.back_gesture(BackGestureEvent::Committed));
    rt.frame(0.016);
    assert!(rt.state.book.is_none(), "Back returns to home library");
    assert!(
        !rt.back_gesture(BackGestureEvent::Committed),
        "home screen lets Android handle Back"
    );
}

#[test]
fn the_activity_header_fits_a_narrow_phone() {
    let mut state = State {
        look: Look {
            theme: ThemeMode::Dark,
            ..Look::default()
        },
        book: Some(book()),
        shelf: Some(Rc::new(Log::default())),
        ..State::default()
    };
    state.open_activity();
    let mut rt = Runtime::new(
        state,
        view,
        (384.0, 800.0),
        Env {
            system_dark: true,
            scale: 1.875,
        },
    );
    rt.frame(0.0);
    let elems = rt.elements();
    let title = elems
        .iter()
        .find(|e| e.key.as_deref() == Some("activity-title"))
        .unwrap();
    let done = elems
        .iter()
        .find(|e| e.key.as_deref() == Some("activity-done"))
        .unwrap();
    assert!(
        done.rect[0] + done.rect[2] + 10.0 <= title.rect[0],
        "back button right {} collides with title left {}",
        done.rect[0] + done.rect[2],
        title.rect[0]
    );
    assert!(
        done.rect[2] >= 48.0 && done.rect[3] >= 48.0,
        "back button is {}x{} dp (must be >= 48x48)",
        done.rect[2],
        done.rect[3]
    );
    assert!(
        title.rect[0] + title.rect[2] <= 384.0 - 18.0,
        "title right {} overflows screen margin",
        title.rect[0] + title.rect[2]
    );
    assert!(
        title.rect[3] < 45.0,
        "title wrapped unexpectedly on 384 dp: height {} pt",
        title.rect[3]
    );
}
