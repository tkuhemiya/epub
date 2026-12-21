//! Changing how the page looks and how the app behaves, through its own controls.

use folio_core::{Align, Formatting, Orientation, ParagraphStyle, Rgb, Schedule, ThemeMode};
use rune::Runtime;

use crate::kit::{book, drag, el, open_panel, press, reading, rest, runtime, tap, words};
use crate::{Panel, State};

// DoD T2, T4, T6, T10: each step takes hold, and the ends hold too.
#[test]
fn type_steps_up_and_down_within_its_range() {
    let (mut rt, desk) = reading();
    open_panel(&mut rt, "open-text");
    let start = rt.state.look.typography;
    for key in [
        "size",
        "line-height",
        "margins",
        "letter-spacing",
        "word-spacing",
    ] {
        press(&mut rt, &format!("{key}-up"));
    }
    let t = rt.state.look.typography;
    assert!(t.scale() > start.scale());
    assert!(t.line_height > start.line_height);
    assert!(t.margin_fraction > start.margin_fraction);
    assert!(t.letter_spacing_em > start.letter_spacing_em);
    assert!(t.word_spacing_em >= t.letter_spacing_em);
    assert_eq!(desk.look.borrow().map(|l| l.typography), Some(t));
    rt.state.set_type(|t| t.with_scale(2.98));
    press(&mut rt, "size-up");
    press(&mut rt, "size-up");
    assert!((rt.state.look.typography.scale() - 3.0).abs() < 1e-3);
    assert_eq!(words(&rt, "size-value"), "300%");
}

// DoD T2: every size on the way from the smallest to the largest reflows without clipping.
#[test]
fn every_text_size_fits_the_page() {
    let (mut rt, _) = reading();
    for step in 0u8..=11 {
        let scale = 0.8 + f32::from(step) * 0.2;
        rt.update(move |s, _| s.set_type(|t| t.with_scale(scale)));
        rest(&mut rt);
        let book = rt.state.book.as_ref().unwrap();
        let settings = book.last_settings().unwrap();
        let layout = book.layout(0, &settings).unwrap();
        for item in layout.pages.iter().flat_map(|p| &p.items) {
            assert!(
                item.y + item.height <= settings.column_height() + 0.5,
                "{scale}"
            );
            assert!(
                item.x + item.width <= settings.column_width() + 0.5,
                "{scale}"
            );
        }
        let drawn = el(&rt, "item-0").rect;
        assert!(drawn[0] >= 0.0 && drawn[0] + drawn[2] <= 412.0, "{scale}");
    }
}

// DoD T7, T9, T14, L3, N1: the choices in the text sheet.
#[test]
fn the_text_sheet_switches_styles() {
    let (mut rt, desk) = reading();
    open_panel(&mut rt, "open-text");
    for key in [
        "align-justify",
        "paragraph-spaced",
        "formatting-plain",
        "mode-scroll",
    ] {
        press(&mut rt, key);
    }
    let look = desk.look.borrow().unwrap();
    assert_eq!(look.typography.align, Align::Justify);
    assert!(matches!(
        look.typography.paragraph,
        ParagraphStyle::Spaced(_)
    ));
    assert_eq!(look.formatting, Formatting::Plain);
    assert!(look.scroll);
    assert!(
        desk.settings.borrow().is_none(),
        "other books keep their look"
    );
    press(&mut rt, "use-for-all");
    assert_eq!(desk.settings.borrow().unwrap().look, look);
    assert!(desk.look.borrow().is_none());
}

// DoD T14: each book keeps its own look.
#[test]
fn another_book_starts_from_the_default() {
    let (mut rt, _) = reading();
    rt.state.set_theme(ThemeMode::Night);
    rt.state.go_home();
    assert_eq!(rt.state.look.theme, ThemeMode::System);
    let mut own = book();
    own.about.look = Some(folio_core::Look {
        theme: ThemeMode::Sepia,
        ..folio_core::Look::default()
    });
    rt.state.show_book(own);
    assert_eq!(rt.state.look.theme, ThemeMode::Sepia);
}

// DoD V1: after a manual theme, "Auto" follows the phone again.
#[test]
fn the_theme_can_follow_the_phone_again() {
    let (mut rt, _) = reading();
    tap(&mut rt, 206.0, 446.0);
    press(&mut rt, "theme-dark");
    assert!(rt.state.look.theme.palette(false).oled());
    press(&mut rt, "theme-system");
    assert_eq!(rt.state.look.theme, ThemeMode::System);
}

// DoD V2, V3: any colours, with a warning when they're hard to read.
#[test]
fn custom_colours_warn_when_contrast_is_low() {
    let (mut rt, desk) = reading();
    tap(&mut rt, 206.0, 446.0);
    press(&mut rt, "theme-custom");
    assert_eq!(rt.state.panel, Some(Panel::Colours));
    press(
        &mut rt,
        "page-ddE8DC"
            .to_uppercase()
            .replace("PAGE", "page")
            .as_str(),
    );
    let palette = desk.look.borrow().unwrap().theme.palette(false);
    assert_eq!(palette.page, Rgb(0xDD, 0xE8, 0xDC));
    assert!(!words(&rt, "contrast").contains("hard to read"));
    press(&mut rt, "ink-D9D4CC");
    assert!(words(&rt, "contrast").contains("hard to read"));
}

fn filter(rt: &Runtime<State>) -> bool {
    rt.find("light-filter").is_some()
}

// DoD V5, V8: warmth and bedtime cover the whole app, from the menu, and go away again.
#[test]
fn warmth_and_bedtime_filter_everything() {
    let (mut rt, desk) = reading();
    tap(&mut rt, 206.0, 446.0);
    assert!(!filter(&rt), "nothing extra is drawn when it's off");
    press(&mut rt, "quick-warm");
    assert!(filter(&rt));
    assert!(desk.settings.borrow().unwrap().light.warm);
    let [x, y, w, h] = el(&rt, "light-filter").rect;
    assert_eq!((x, y), (0.0, 0.0));
    assert!(w >= 411.0 && h >= 891.0);
    press(&mut rt, "quick-warm");
    assert!(!filter(&rt));
    press(&mut rt, "quick-bedtime");
    assert!(filter(&rt));
}

// DoD V6: off, sunset or set times.
#[test]
fn the_warmth_schedule_is_set_in_the_light_sheet() {
    let (mut rt, _) = reading();
    open_panel(&mut rt, "open-light");
    press(&mut rt, "schedule-sun");
    let Schedule::Sun { lat, .. } = rt.state.prefs.light.schedule else {
        panic!("not following the sun");
    };
    assert!((lat - 51.5).abs() < 0.1, "London is at {lat}");
    press(&mut rt, "schedule-times");
    press(&mut rt, "schedule-on-up");
    assert_eq!(words(&rt, "schedule-on-value"), "21:45");
    press(&mut rt, "schedule-off");
    assert_eq!(rt.state.prefs.light.schedule, Schedule::Off);
}

// DoD V7: a swipe down the edge dims past the phone's own lowest, without turning the page.
#[test]
fn an_edge_swipe_sets_the_brightness() {
    let (mut rt, desk) = reading();
    let start = crate::kit::at(&rt);
    drag(&mut rt, (12.0, 200.0), (12.0, 700.0));
    let light = desk.settings.borrow().unwrap().light;
    assert!(light.brightness.is_some_and(|b| b < 0.2), "{light:?}");
    assert_eq!(light.backlight(), Some(0.0));
    assert!(light.dim() < 1.0);
    assert!(filter(&rt), "the page itself is darker");
    assert_eq!(crate::kit::at(&rt), start);
    drag(&mut rt, (12.0, 450.0), (200.0, 455.0));
    assert_eq!(crate::kit::at(&rt), start, "at the start, back stays put");
}

// DoD A2: silence is a switch for this session, or for every one.
#[test]
fn silence_lasts_the_session_unless_always() {
    let (mut rt, _) = reading();
    tap(&mut rt, 206.0, 446.0);
    press(&mut rt, "quick-silence");
    assert!(rt.state.prefs.quiet.on);
    rt.update(|s, _| s.go_home());
    assert!(!rt.state.prefs.quiet.on);
    rt.update(|s, _| s.show_book(book()));
    assert!(!rt.state.prefs.quiet.on);
    rest(&mut rt);
    open_panel(&mut rt, "open-settings");
    press(&mut rt, "quiet-always");
    rt.update(|s, _| s.go_home());
    rt.update(|s, _| s.show_book(book()));
    assert!(rt.state.prefs.quiet.on);
}

// DoD I5: the lock holds the way the phone is held, and is saved.
#[test]
fn rotation_locks_from_the_menu() {
    let (mut rt, desk) = reading();
    tap(&mut rt, 206.0, 446.0);
    press(&mut rt, "quick-rotation");
    let saved = desk.settings.borrow().unwrap();
    assert_eq!(saved.controls.orientation, Orientation::Portrait);
    press(&mut rt, "quick-rotation");
    let saved = desk.settings.borrow().unwrap();
    assert_eq!(saved.controls.orientation, Orientation::Free);
}

// DoD R2: a change mid-session shows at the right page.
#[test]
fn each_page_is_logged_with_its_settings() {
    let (mut rt, desk) = reading();
    tap(&mut rt, 380.0, 800.0);
    rt.state.set_theme(ThemeMode::Sepia);
    rest(&mut rt);
    tap(&mut rt, 380.0, 800.0);
    let theme = |i: usize| {
        let pages = desk.pages.borrow();
        let found = pages[i].settings.iter().find(|(k, _)| *k == "theme");
        found.unwrap().1.clone()
    };
    assert_eq!((theme(0).as_str(), theme(1).as_str()), ("system", "sepia"));
    let pages = desk.pages.borrow();
    for key in [
        "face",
        "size",
        "letter-spacing",
        "warmth",
        "brightness",
        "bionic",
    ] {
        assert!(pages[0].settings.iter().any(|(k, _)| *k == key), "{key}");
    }
}

// Settings are reachable with no book open, and deleting the log asks first (R6).
#[test]
fn settings_open_from_home_and_deleting_asks() {
    let state = State {
        shelf: Some(std::rc::Rc::new(crate::kit::Desk::default())),
        ..State::default()
    };
    let mut rt = runtime(state);
    press(&mut rt, "home-settings");
    press(&mut rt, "delete-log");
    assert!(rt.find("delete-log-yes").is_some());
    press(&mut rt, "delete-log-yes");
    assert!(!rt.state.confirm_delete);
    press(&mut rt, "close-panel");
    assert!(rt.state.panel.is_none());
}
