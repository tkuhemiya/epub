//! The reading screen, headless at S24 FE size.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::rc::Rc;

use folio_core::{Face, Look, Settings, ThemeMode};
use folio_doc::{Styling, parse_chapter};
use folio_layout::{ItemKind, paginate};
use rune::{ElementInfo, Env, Runtime};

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
    let xhtml = format!(
        r#"<html xmlns="http://www.w3.org/1999/xhtml"><head><title>{title}</title></head><body>{body}</body></html>"#
    );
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

#[derive(Debug, Default)]
struct Prefs(RefCell<Option<Look>>);

impl Shelf for Prefs {
    fn save_spot(&self, _book: &str, _spot: Spot) {}
    fn save_look(&self, _book: &str, look: Option<&Look>) {
        *self.0.borrow_mut() = look.copied();
    }
}

fn look(theme: ThemeMode) -> Look {
    Look {
        theme,
        ..Look::default()
    }
}

fn el(rt: &Runtime<State>, key: &str) -> ElementInfo {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("no {key}"))
}

fn reader(theme: ThemeMode) -> Runtime<State> {
    let state = State {
        look: look(theme),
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
        ThemeMode::Night,
    ] {
        let rt = reader(theme);
        assert!(rt.find("item-0").is_some(), "{theme:?}: no text");
        assert!(rt.find("progress").is_some(), "{theme:?}: no progress bar");
        assert!(rt.find("title").is_none(), "{theme:?}: home screen showing");
    }
}

#[test]
fn tap_zones_turn_pages_and_open_the_menu() {
    // DoD I1: the left side goes back, the right forward, the centre opens the menu.
    let mut rt = reader(ThemeMode::Light);
    let shelf = Rc::new(Recorder::default());
    rt.state.shelf = Some(shelf.clone());
    let start = at(&rt);
    tap(&mut rt, 380.0, 600.0);
    let second = at(&rt);
    assert!(second > start, "forward tap did not turn");
    tap(&mut rt, 380.0, 600.0);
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
        tap(&mut rt, 380.0, 600.0);
    }
    assert_eq!(at(&rt).chapter, 1, "ends in the last chapter");
    let end = at(&rt);
    tap(&mut rt, 380.0, 600.0);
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
    let first = paginate(&ch, &portrait, &mut RuneMeasure::new(Face::Literata), &none);
    assert!(first.pages.len() > 3);
    let page = first.pages.len() / 2;
    let pos = first.pages[page].start;
    let turned = paginate(
        &ch,
        &landscape,
        &mut RuneMeasure::new(Face::Literata),
        &none,
    );
    assert!(turned.page_of(pos) < turned.pages.len());
    let back = paginate(&ch, &portrait, &mut RuneMeasure::new(Face::Literata), &none);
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
    let x_height_mm =
        s.font_size() * crate::fonts::x_height(s.look.typography.face) * crate::MM_PER_POINT;
    assert!((1.45..1.6).contains(&x_height_mm), "{x_height_mm} mm");
}

fn swipe(rt: &mut Runtime<State>, from: (f32, f32), to: (f32, f32)) {
    rt.pointer_down(from.0, from.1);
    for i in 1..=8u8 {
        let t = f32::from(i) / 8.0;
        rt.pointer_move(from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
        rt.frame(0.008);
    }
    rt.pointer_up(to.0, to.1);
    rt.frame(0.016);
}

#[test]
fn swipes_turn_pages_on_either_axis_and_never_double_as_taps() {
    // DoD I1: swipe up or left goes forward, down or right goes back, one page each.
    let mut rt = reader(ThemeMode::Light);
    let start = at(&rt);
    swipe(&mut rt, (206.0, 700.0), (206.0, 250.0));
    let one = at(&rt);
    assert!(one > start, "swipe up should turn forward");
    swipe(&mut rt, (330.0, 450.0), (60.0, 450.0));
    let two = at(&rt);
    assert!(two > one, "swipe left should turn forward");
    swipe(&mut rt, (206.0, 250.0), (206.0, 700.0));
    assert_eq!(at(&rt), one, "swipe down should go back exactly one page");
    swipe(&mut rt, (60.0, 450.0), (330.0, 450.0));
    assert_eq!(
        at(&rt),
        start,
        "swipe right should go back exactly one page"
    );
    assert!(
        !rt.state.menu,
        "a swipe through the centre must not open the menu"
    );
}

#[test]
fn a_turn_swaps_whole_pages_within_150_ms() {
    // DoD N2: the old page goes at once, and the new one is in place within 150 ms as one sheet;
    // lines never morph.
    let mut rt = reader(ThemeMode::Light);
    assert!(rt.find("page-0-0").is_some(), "page sheet missing");
    tap(&mut rt, 380.0, 450.0);
    assert!(!mounted(&rt, "page-0-0"), "the old page is still on screen");
    for _ in 0..8 {
        rt.frame(0.016);
    }
    let page = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("page-0-1"))
        .expect("the next page should mount as its own sheet");
    assert!(page.opacity > 0.98, "still fading after 150 ms");
    assert!(page.rect[0].abs() < 0.5, "still moving after 150 ms");
}

#[test]
fn the_first_frame_of_a_turn_is_the_new_page() {
    // DoD Q2, N2: no frame shows the old page, or nothing, once the touch is answered.
    let mut rt = reader(ThemeMode::Light);
    tap(&mut rt, 380.0, 450.0);
    let shows = |key: &str| {
        rt.elements()
            .iter()
            .find(|e| e.key.as_deref() == Some(key))
            .map_or(0.0, |e| e.opacity)
    };
    let (old, new) = (shows("page-0-0"), shows("page-0-1"));
    assert!(old < 0.01, "the old page still shows at {old}");
    assert!(new > 0.99, "the new page only shows at {new}");
}

/// Whether a keyed node is still in the tree, leaving ones included (`find` skips those).
fn mounted(rt: &Runtime<State>, key: &str) -> bool {
    rt.tree.nodes.iter().any(|n| n.key.as_deref() == Some(key))
}

#[test]
fn tapping_the_progress_bar_opens_the_menu() {
    // DoD N5, I1: the bar at the bottom leads to the menu, never turns the page.
    let mut rt = reader(ThemeMode::Light);
    let start = at(&rt);
    let (x, y) = rt.find("progress-track").unwrap();
    tap(&mut rt, x, y);
    assert!(
        rt.state.menu,
        "tapping the progress bar should open the menu"
    );
    assert_eq!(at(&rt), start);
}

#[test]
fn a_theme_changes_colours_and_nothing_else() {
    // DoD V4, N3: every word stays where it was, paged or scrolled.
    for scroll in [false, true] {
        let mut rt = reader(ThemeMode::Light);
        rt.update(move |s, _| {
            s.restyle(|l| l.scroll = scroll);
            s.book.as_mut().unwrap().at.pos.block = 12;
        });
        crate::kit::rest(&mut rt);
        let placed = |rt: &Runtime<State>| -> Vec<_> {
            let lines = rt.elements().into_iter().filter(|e| {
                let key = e.key.as_deref().unwrap_or_default();
                key.starts_with("item-")
            });
            lines.map(|e| (e.key, e.rect, e.text)).collect()
        };
        let light = placed(&rt);
        assert!(light.len() > 3);
        let laid_out = rt.state.book.as_ref().unwrap().last_settings();
        for theme in [ThemeMode::Dark, ThemeMode::Sepia, ThemeMode::Night] {
            rt.update(move |s, _| s.set_theme(theme));
            crate::kit::rest(&mut rt);
            assert_eq!(placed(&rt), light, "{theme:?} moved the text");
            let now = rt.state.book.as_ref().unwrap().last_settings();
            assert_eq!(now, laid_out, "{theme:?} laid the chapter out again");
        }
    }
}

#[test]
fn theme_and_face_survive_a_relaunch() {
    // Prefs persist like spots (DoD N4).
    let shelf = Rc::new(Prefs::default());
    let mut rt = reader(ThemeMode::Light);
    rt.state.shelf = Some(shelf.clone());
    tap(&mut rt, 206.0, 446.0);
    assert!(rt.state.menu);
    rt.click("theme-night");
    assert!(rt.state.menu, "picking a theme keeps the menu open");
    rt.click("open-text");
    rt.frame(0.016);
    crate::kit::press(&mut rt, "face-inter");
    assert!(
        rt.state.panel.is_some(),
        "picking a face keeps the sheet open"
    );
    assert_eq!(rt.state.look.theme, ThemeMode::Night);
    assert_eq!(rt.state.look.typography.face, Face::Inter);
    let kept = *shelf.0.borrow();
    let mut again = reader(ThemeMode::Light);
    let mut opened = book();
    opened.about.look = kept;
    again.state.apply_prefs(Settings::default());
    again.state.show_book(opened);
    again.frame(0.0);
    assert_eq!(again.state.look.theme, ThemeMode::Night);
    assert_eq!(again.state.look.typography.face, Face::Inter);
}

#[test]
fn the_menu_shows_the_chapter_title_and_48dp_chips() {
    let mut rt = reader(ThemeMode::Light);
    tap(&mut rt, 206.0, 446.0);
    let chapter = el(&rt, "menu-chapter");
    assert!(
        chapter
            .text
            .as_deref()
            .is_some_and(|t| t.starts_with("One ·")),
        "{:?}",
        chapter.text
    );
    for key in ["theme-light", "theme-sepia", "open-text", "open-activity"] {
        let chip = el(&rt, key);
        assert!(chip.rect[3] >= 48.0, "{key} is {} dp tall", chip.rect[3]);
        assert_eq!(chip.role, "button", "{key}");
    }
    assert_eq!(el(&rt, "theme-light").role, "button");
}

#[test]
fn a_chapter_without_a_title_falls_back_to_chapter_n_of_m() {
    let mut untitled = chapter("One", 30);
    untitled.title = None;
    let chapters = vec![untitled, chapter("Two", 30)];
    let book = Some(Book::new(
        "t".into(),
        "A Test".into(),
        chapters,
        HashMap::new(),
    ));
    let mut rt = crate::kit::runtime(State {
        book,
        ..State::default()
    });
    tap(&mut rt, 206.0, 446.0);
    let chapter = el(&rt, "menu-chapter");
    assert!(
        chapter
            .text
            .as_deref()
            .is_some_and(|t| t.contains("Chapter 1 of 2")),
        "{:?}",
        chapter.text
    );
}

#[test]
fn small_caps_drawn_height_matches_paginated_height() {
    // One conversion feeds measuring and drawing, so small-caps tracking cannot re-wrap a measured line.
    let xhtml = concat!(
        r#"<html xmlns="http://www.w3.org/1999/xhtml"><head><title>Caps</title></head><body>"#,
        r#"<p style="font-variant: small-caps">"#,
        "It was a dark and stormy night; the rain fell in torrents, except at occasional ",
        "intervals, when it was checked by a violent gust of wind which swept up the streets ",
        "(for it is in London that our scene lies), rattling along the housetops, and fiercely ",
        "agitating the scanty flame of the lamps that struggled against the darkness. ",
        "Twelve more words keep this wrapping across several lines of the column.",
        "</p>",
        "<p>It was a dark and stormy night; the rain fell in torrents, except at occasional ",
        "intervals, when it was checked by a violent gust of wind which swept up the streets. ",
        r#"Names such as <span style="font-variant: small-caps">"#,
        "mrs saville of england and the roman year mdcccxviii and other abbreviations",
        r#"</span> must not re-wrap when small-cap glyphs are wider than the letters they replace."#,
        "</p></body></html>",
    );
    let ch = parse_chapter(xhtml, "c.xhtml", Styling::Publisher, &mut |_| None).unwrap();
    let state = State {
        look: look(ThemeMode::Dark),
        book: Some(Book::new(
            "caps".into(),
            "Caps".into(),
            vec![ch],
            HashMap::new(),
        )),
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
    let settings = rt.state.page_settings(S24_FE.0, S24_FE.1, 0.0, 0.0);
    let layout = rt
        .state
        .book
        .as_ref()
        .unwrap()
        .layout(0, &settings)
        .unwrap();
    assert!(
        layout
            .runs
            .iter()
            .map(|r| &r.paragraph)
            .any(|p| p.style.small_caps),
        "the first paragraph should be prepared in small caps"
    );
    assert!(
        layout
            .runs
            .iter()
            .map(|r| &r.paragraph)
            .any(|p| !p.style.small_caps && p.text.contains("MRS SAVILLE")),
        "a normal paragraph should draw its small-caps span for the height check"
    );
    let page = &layout.pages[0];
    let mut text_items = 0usize;
    for (i, item) in page.items.iter().enumerate() {
        if !matches!(item.kind, ItemKind::Text { .. }) {
            continue;
        }
        text_items += 1;
        let drawn = el(&rt, &format!("item-{i}"));
        // Sub-pixel rounding is fine; a re-wrap would add a whole line (~line-height).
        assert!(
            (drawn.rect[3] - item.height).abs() < 1.0,
            "item-{i} drawn height {} != paginated {} (re-wrapped?)",
            drawn.rect[3],
            item.height
        );
    }
    assert!(text_items > 0, "page should hold the small-caps paragraph");
}

#[test]
fn lazy_book_loads_only_requested_chapters_and_estimates_progress() {
    use std::cell::Cell;
    use std::rc::Rc;

    use crate::ChapterLoader;

    // DoD Q3, N5: opening a book parses only the active chapter and computes progress from sizes.
    let loaded_calls = Rc::new(Cell::new(0usize));
    let calls = Rc::clone(&loaded_calls);
    let loader = ChapterLoader(Rc::new(move |idx: usize, _| {
        calls.set(calls.get() + 1);
        let xhtml = format!(
            r#"<html xmlns="http://www.w3.org/1999/xhtml"><head><title>Ch {idx}</title></head><body><p>Body {idx}</p></body></html>"#
        );
        let ch = parse_chapter(&xhtml, "c.xhtml", Styling::Publisher, &mut |_| None).unwrap();
        Some((ch, HashMap::new()))
    }));
    let book = Book::new_lazy("lazy".into(), "Lazy".into(), vec![100, 300], loader);
    assert_eq!(book.chapter_count(), 2);
    assert_eq!(
        loaded_calls.get(),
        0,
        "no chapters parsed before first read"
    );
    let ch0 = book.chapter(0).unwrap();
    assert_eq!(ch0.title.as_deref(), Some("Ch 0"));
    assert_eq!(loaded_calls.get(), 1);
    let _cached = book.chapter(0).unwrap();
    assert_eq!(loaded_calls.get(), 1, "second read hits chapter cache");
    assert_eq!(book.progress(), 0.0);

    // DoD Q2: the chapter a turn leads to is laid out once the page has been still for a moment.
    let settings = State::default().page_settings(384.0, 853.0, 24.0, 24.0);
    let layout = book.layout(0, &settings).unwrap();
    assert_eq!(book.get_ready(&layout, &settings, 1_000), Some(1_400));
    assert_eq!(book.get_ready(&layout, &settings, 1_399), Some(1_400));
    // The menu was open meanwhile, and closing it shouldn't stutter either.
    book.covered(1_400);
    assert_eq!(book.get_ready(&layout, &settings, 1_401), Some(1_800));
    assert_eq!(loaded_calls.get(), 1, "the next chapter came too early");
    assert_eq!(book.get_ready(&layout, &settings, 1_800), None);
    assert_eq!(loaded_calls.get(), 2, "the next chapter isn't ready");
}
