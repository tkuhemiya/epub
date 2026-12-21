use std::collections::HashMap;

use folio_core::ThemeMode;
use rune::{Env, Runtime};

use crate::{Book, Shelf, Spot, State, view};

const S24_FE: (f32, f32) = (412.0, 892.0);

fn runtime(state: State, dark: bool) -> Runtime<State> {
    let mut rt = Runtime::new(
        state,
        view,
        S24_FE,
        Env {
            system_dark: dark,
            scale: 2.625,
        },
    );
    rt.frame(0.0);
    rt
}

#[test]
fn home_renders_in_light_and_dark() {
    for dark in [false, true] {
        let rt = runtime(State::default(), dark);
        assert!(rt.find("title").is_some(), "title missing (dark = {dark})");
        assert!(rt.find("hint").is_some());
        assert!(rt.find("opened").is_none());
    }
}

#[test]
fn every_theme_renders() {
    for theme in [
        ThemeMode::Light,
        ThemeMode::Dark,
        ThemeMode::Sepia,
        ThemeMode::Night,
    ] {
        let rt = runtime(
            State {
                theme,
                ..State::default()
            },
            false,
        );
        assert!(rt.find("title").is_some(), "{theme:?}");
    }
}

#[test]
fn an_opened_file_shows_on_screen() {
    let mut state = State::default();
    state.open_url("content://com.sec.android.app.myfiles.FileProvider/device_storage/0/Download/very-long-book-title.epub");
    let rt = runtime(state, false);
    let info = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("opened"))
        .unwrap();
    assert!(info.wrap, "long opened URI must wrap");
    assert!(
        info.rect[2] <= S24_FE.0,
        "opened URI wider than the screen: {}",
        info.rect[2]
    );
}

#[test]
fn body_line_height_is_in_points() {
    // At S24 FE width (412 dp) the hint fits on one line at 18 pt × 1.45 = 26.1 pt (not 1.45 pt).
    let rt = runtime(State::default(), false);
    let hint = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("hint"))
        .unwrap();
    assert!(
        hint.rect[3] >= 25.0,
        "BODY hint height {} pt looks collapsed",
        hint.rect[3]
    );
    // At narrow phone width (384 dp, e.g. Galaxy A12) the hint wraps to two non-overlapping lines.
    let mut narrow = Runtime::new(
        State::default(),
        view,
        (384.0, 800.0),
        Env {
            system_dark: false,
            scale: 1.875,
        },
    );
    narrow.frame(0.0);
    let hint = narrow
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("hint"))
        .unwrap();
    assert!(
        hint.rect[3] >= 50.0,
        "wrapped BODY hint height {} pt looks collapsed",
        hint.rect[3]
    );
}

#[test]
fn an_open_error_wraps_inside_the_screen() {
    // DoD L7: a bad file shows a short message that wraps; it must not overlap.
    let state = State {
        open_error: Some(
            "That file could not be read. Try another copy of the book. That file could not be read."
                .into(),
        ),
        ..State::default()
    };
    let rt = runtime(state, false);
    let info = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("open-error"))
        .unwrap();
    assert!(
        info.rect[2] <= S24_FE.0,
        "error wider than the screen: {}",
        info.rect[2]
    );
    assert!(
        info.rect[3] > 20.0,
        "wrapped error should be more than one line, height {}",
        info.rect[3]
    );
}

#[test]
fn reading_chrome_is_off_on_home_and_activity() {
    // DoD A1, A5
    assert!(!State::default().reading_chrome());
    let mut s = State {
        book: Some(Book::new(
            "id".into(),
            "t".into(),
            Vec::new(),
            HashMap::new(),
        )),
        ..State::default()
    };
    assert!(s.reading_chrome());
    s.open_activity();
    assert!(!s.reading_chrome());
}

#[derive(Debug)]
struct EmptyShelf;

impl Shelf for EmptyShelf {
    fn save_spot(&self, _book: &str, _spot: Spot) {}
}

#[test]
fn the_home_activity_button_is_48dp() {
    let rt = runtime(
        State {
            shelf: Some(std::rc::Rc::new(EmptyShelf)),
            ..State::default()
        },
        false,
    );
    let btn = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("home-activity"))
        .unwrap();
    assert!(btn.rect[3] >= 48.0, "home activity is {} dp", btn.rect[3]);
    assert_eq!(btn.role, "button");
}
