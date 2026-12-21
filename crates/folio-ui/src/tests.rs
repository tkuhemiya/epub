use folio_core::ThemeMode;
use rune::{Env, Runtime};

use crate::{Shelf, Spot, State, view};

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
    state.open_url("content://com.sec.android.app.myfiles/book.epub");
    let rt = runtime(state, false);
    assert!(rt.find("opened").is_some());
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
