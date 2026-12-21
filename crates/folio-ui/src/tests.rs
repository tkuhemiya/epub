use folio_core::ThemeMode;
use rune::{Env, Runtime};

use crate::{State, view};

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
        ThemeMode::OledBlack,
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
fn home_error_text_wraps_within_margins() {
    let mut rt = runtime(
        State {
            open_error: Some(
                "That file could not be read. Try another copy of the book.".to_owned(),
            ),
            ..State::default()
        },
        false,
    );
    rt.set_safe_area([24.0, 24.0, 24.0, 24.0]);
    rt.frame(0.0);
    let hint = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("hint"))
        .expect("hint");
    let right_edge = hint.target[0] + hint.target[2];
    assert!(
        right_edge <= S24_FE.0 - 20.0,
        "error hint runs past the right margin: box {:?}",
        hint.target
    );
    assert!(
        hint.target[2] <= S24_FE.0 - 48.0,
        "hint should not span full window width: {:?}",
        hint.target
    );
}

#[test]
fn an_opened_file_shows_on_screen() {
    let mut state = State::default();
    state.open_url("content://com.sec.android.app.myfiles/book.epub");
    let rt = runtime(state, false);
    assert!(rt.find("opened").is_some());
}
