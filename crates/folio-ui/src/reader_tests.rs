//! The reading screen, headless at S24 FE size.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::rc::Rc;

use folio_core::ThemeMode;
use folio_doc::{Styling, parse_chapter};
use folio_layout::paginate;
use rune::{Env, Runtime};

use crate::{Book, RuneMeasure, Shelf, Spot, State, view};

const S24_FE: (f32, f32) = (412.0, 892.0);

fn chapter(title: &str, paragraphs: usize) -> folio_doc::Chapter {
    let mut body = format!("<h2>{title}</h2>");
    for i in 0..paragraphs {
        write!(
            body,
            "<p>Paragraph {i}. It was a dark and stormy night; the rain fell in torrents, except at occasional intervals, when it was checked by a violent gust of wind which swept up the streets.</p>"
        )
        .unwrap();
    }
    let xhtml = format!(r#"<html xmlns="http://www.w3.org/1999/xhtml"><body>{body}</body></html>"#);
    parse_chapter(&xhtml, "c.xhtml", Styling::Publisher, &mut |_| None).unwrap()
}

fn book() -> Book {
    let chapters = vec![chapter("One", 30), chapter("Two", 30)];
    Book::new(
        "test-book".into(),
        "A Test".into(),
        chapters,
        HashMap::new(),
    )
}

#[derive(Debug, Default)]
struct Recorder(RefCell<Vec<Spot>>);

impl Shelf for Recorder {
    fn save_spot(&self, _book: &str, spot: Spot) {
        self.0.borrow_mut().push(spot);
    }
}

fn reader(theme: ThemeMode) -> Runtime<State> {
    let state = State {
        theme,
        book: Some(book()),
        ..State::default()
    };
    let mut rt = Runtime::new(
        state,
        view,
        S24_FE,
        Env {
            system_dark: false,
            scale: 2.625,
        },
    );
    rt.frame(0.0);
    rt
}

fn tap(rt: &mut Runtime<State>, x: f32, y: f32) {
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.016);
}

fn at(rt: &Runtime<State>) -> Spot {
    rt.state.book.as_ref().unwrap().at
}

#[test]
fn a_page_of_text_and_the_progress_bar_render_in_every_theme() {
    // DoD N1, N5
    for theme in [
        ThemeMode::Light,
        ThemeMode::Dark,
        ThemeMode::Sepia,
        ThemeMode::OledBlack,
    ] {
        let rt = reader(theme);
        assert!(rt.find("item-0").is_some(), "{theme:?}: no text");
        assert!(rt.find("progress").is_some(), "{theme:?}: no progress bar");
        assert!(rt.find("title").is_none(), "{theme:?}: home screen showing");
    }
}

#[test]
fn open_error_banner_clears_on_tap() {
    // DoD L7
    let mut rt = reader(ThemeMode::Light);
    rt.state.open_error = Some("That file is not a readable EPUB.".into());
    rt.state.tap(380.0, 800.0);
    assert!(
        rt.state.open_error.is_none(),
        "tap must clear a stale open error"
    );
}

#[test]
fn tap_zones_turn_pages_and_open_the_menu() {
    // DoD I1: left 30% back, right forward, centre menu.
    let mut rt = reader(ThemeMode::Light);
    let shelf = Rc::new(Recorder::default());
    rt.state.shelf = Some(shelf.clone());
    let start = at(&rt);
    tap(&mut rt, 380.0, 800.0);
    let second = at(&rt);
    assert!(second > start, "forward tap did not turn");
    tap(&mut rt, 380.0, 800.0);
    assert!(at(&rt) > second);
    tap(&mut rt, 30.0, 400.0);
    assert_eq!(at(&rt), second, "back tap returns to the same page start");
    // DoD N4: every turn is saved.
    assert_eq!(shelf.0.borrow().len(), 3);
    tap(&mut rt, 206.0, 446.0);
    assert!(rt.state.menu);
    assert!(rt.find("menu").is_some());
    tap(&mut rt, 206.0, 446.0);
    assert!(!rt.state.menu, "any tap closes the menu");
    assert_eq!(at(&rt), second, "closing the menu doesn't turn");
}

#[test]
fn turning_past_a_chapter_end_continues_into_the_next() {
    let mut rt = reader(ThemeMode::Light);
    for _ in 0..200 {
        tap(&mut rt, 380.0, 800.0);
    }
    assert_eq!(at(&rt).chapter, 1, "ends in the last chapter");
    let end = at(&rt);
    tap(&mut rt, 380.0, 800.0);
    assert_eq!(at(&rt), end, "the last page stays put");
    // Back across the boundary lands on the last page of chapter one.
    while at(&rt).chapter == 1 && at(&rt).pos != folio_doc::Position::default() {
        tap(&mut rt, 30.0, 400.0);
    }
    tap(&mut rt, 30.0, 400.0);
    assert_eq!(at(&rt).chapter, 0);
    assert!(at(&rt).pos > folio_doc::Position::default());
}

#[test]
fn rune_pagination_is_stable_across_rotation() {
    // DoD N3, with the real text engine.
    let ch = chapter("One", 60);
    let s = State::default();
    let portrait = s.page_settings(412.0, 892.0, 0.0, 0.0);
    let landscape = s.page_settings(892.0, 412.0, 0.0, 0.0);
    let none = |_: &str| None;
    let first = paginate(&ch, &portrait, &mut RuneMeasure, &none);
    assert!(first.pages.len() > 3);
    let page = first.pages.len() / 2;
    let pos = first.pages[page].start;
    let turned = paginate(&ch, &landscape, &mut RuneMeasure, &none);
    assert!(turned.page_of(pos) < turned.pages.len());
    let back = paginate(&ch, &portrait, &mut RuneMeasure, &none);
    assert_eq!(back, first);
    assert_eq!(back.page_of(pos), page);
    for p in &first.pages {
        let bottom = p.items.last().map_or(0.0, |i| i.y + i.height);
        assert!(bottom <= portrait.column_height() + 0.01);
    }
}

#[test]
fn default_body_text_meets_the_x_height_target() {
    // DoD T1: 1.5 mm x-height on the S24 FE.
    let s = State::default();
    let x_height_mm = s.font_size() * 0.546 * crate::MM_PER_POINT;
    assert!((1.45..1.6).contains(&x_height_mm), "{x_height_mm} mm");
}
