//! The reading menu: where you are, the scrubber, the theme, and the way to everything else.
//! It sits in the lower part of the screen, within reach of a thumb (DoD I5).

use folio_core::{Orientation, ThemeMode, pace};
use rune::{BackGestureEvent, Cx, El, Tx, col, row, text};

use crate::state::{Panel, State};
use crate::style::{CAPTION, TABULAR, color};
use crate::widgets::{Paint, TITLE, action, choice, slider};
use crate::{Book, sheets};

const SIDE: f32 = 20.0;

pub fn view(s: &State, book: &Book, p: Paint, cx: &mut Cx<State>) -> El {
    let (width, _) = cx.window_size();
    let inner = width.min(sheets::WIDEST) - 2.0 * SIDE;
    sheets::frame("menu", p, cx)
        .px(SIDE)
        .gap(12.0)
        .on_back_gesture(|s: &mut State, ev, _| {
            if ev == BackGestureEvent::Committed {
                s.menu = false;
            }
            true
        })
        .child(place(s, book, p))
        .child(scrubber(s, book, inner, p))
        .child(themes(s))
        .child(quick(s, cx, p))
        .child(ways(s, p))
}

/// The book, the chapter, and how long is left at the reader's own pace (P5).
fn place(s: &State, book: &Book, p: Paint) -> El {
    let (at, progress) = match s.scrub {
        Some(v) => (book.spot_at(v), v),
        None => (book.at, book.progress()),
    };
    let percent = (progress * 100.0).round();
    let chapter = format!("{} · {percent}%", book.chapter_title(at));
    let mut lines = col()
        .w_full()
        .gap(3.0)
        .child(
            text(book.title.clone())
                .key("menu-title")
                .font(TITLE)
                .color(p.ink)
                .w_full()
                .truncate(),
        )
        .child(
            text(chapter)
                .key("menu-chapter")
                .font(TABULAR)
                .color(p.muted)
                .w_full()
                .truncate(),
        );
    if let Some((chapter, whole)) = s.time_left() {
        lines = lines.child(
            text(format!(
                "{} left in chapter · {} in book",
                span(chapter),
                span(whole)
            ))
            .key("time-left")
            .font(TABULAR)
            .color(p.muted),
        );
    }
    lines
}

/// "12 min", "3 h 5 min".
fn span(minutes: f32) -> String {
    let m = minutes.ceil().max(1.0);
    if m < 60.0 {
        return format!("{m:.0} min");
    }
    format!("{:.0} h {:.0} min", (m / 60.0).floor(), m % 60.0)
}

/// N5: the whole book, with a mark where each chapter starts. Letting go jumps there.
fn scrubber(s: &State, book: &Book, width: f32, p: Paint) -> El {
    let at = s.scrub.unwrap_or_else(|| book.progress());
    slider(
        "scrubber",
        "Place in the book",
        at,
        width,
        &book.chapter_marks(),
        p,
        |s: &mut State, v, done, _tx: &mut Tx| {
            s.scrub = Some(v);
            if done && let Some(to) = s.book.as_ref().map(|b| b.spot_at(v)) {
                s.jump(to);
                s.menu = true;
            }
        },
    )
}

/// A theme swatch painted in that theme's page and text colours, with a ring when selected.
fn theme_chip(key: &'static str, label: &'static str, mode: ThemeMode, selected: bool) -> El {
    let pal = mode.palette(false);
    let ink = color(pal.text);
    let ring = if selected { 2.0 } else { 1.0 };
    let ring_ink = if selected { ink } else { ink.alpha(0.28) };
    row()
        .key(key)
        .h(48.0)
        .grow(1.0)
        .center()
        .role("button")
        .a11y_selected(selected)
        .child(
            row()
                .h(38.0)
                .w_full()
                .center()
                .radius(19.0)
                .fill(color(pal.page))
                .border(ring, ring_ink)
                .child(text(label).font(CAPTION).color(ink)),
        )
}

/// V1: "Auto" follows the phone; the rest stay put. "Yours" opens the custom colours (V2).
fn themes(s: &State) -> El {
    let now = s.look.theme;
    let mut themes = row().w_full().gap(6.0);
    for (key, label, mode) in [
        ("theme-system", "Auto", ThemeMode::System),
        ("theme-light", "Light", ThemeMode::Light),
        ("theme-sepia", "Sepia", ThemeMode::Sepia),
        ("theme-dark", "Dark", ThemeMode::Dark),
        ("theme-night", "Night", ThemeMode::Night),
    ] {
        themes = themes.child(
            theme_chip(key, label, mode, now == mode)
                .on_press(move |s: &mut State| s.set_theme(mode)),
        );
    }
    let own = matches!(now, ThemeMode::Custom(_));
    themes.child(
        theme_chip("theme-custom", "Yours", now, own)
            .on_press(|s: &mut State| s.panel = Some(Panel::Colours)),
    )
}

/// The switches wanted mid-page: warmth (V5), bedtime (V8), silence (A2) and rotation (I5).
fn quick(s: &State, cx: &mut Cx<State>, p: Paint) -> El {
    let (width, height) = cx.window_size();
    let locked = s.prefs.controls.orientation != Orientation::Free;
    let held = if width > height {
        Orientation::Landscape
    } else {
        Orientation::Portrait
    };
    row()
        .w_full()
        .justify_between()
        .gap(4.0)
        .child(
            choice("quick-warm", "Warm", s.prefs.light.warm, p)
                .on_press(|s: &mut State| s.adjust(|p| p.light.warm = !p.light.warm)),
        )
        .child(
            choice("quick-bedtime", "Bedtime", s.prefs.light.bedtime, p)
                .on_press(|s: &mut State| s.adjust(|p| p.light.bedtime = !p.light.bedtime)),
        )
        .child(
            choice("quick-silence", "Silence", s.prefs.quiet.on, p)
                .on_press(|s: &mut State| s.prefs.quiet.on = !s.prefs.quiet.on),
        )
        .child(
            choice("quick-rotation", "Lock rotation", locked, p).on_press(move |s: &mut State| {
                s.adjust(|p| {
                    p.controls.orientation = if locked { Orientation::Free } else { held };
                });
            }),
        )
}

fn ways(s: &State, p: Paint) -> El {
    let open = |key, label, panel| {
        action(key, label, p).on_press(move |s: &mut State| s.panel = Some(panel))
    };
    let mut ways = col().w_full().gap(8.0);
    if !s.jumps.is_empty() {
        ways =
            ways.child(row().w_full().child(
                action("menu-back", "← Back to where you were", p).on_press(State::jump_back),
            ));
    }
    ways.child(
        row()
            .w_full()
            .gap(8.0)
            .child(open("open-contents", "Contents", Panel::Contents))
            .child(open("open-search", "Search", Panel::Search))
            .child(open("open-notes", "Notes", Panel::Notes)),
    )
    .child(
        row()
            .w_full()
            .gap(8.0)
            .child(open("open-text", "Text", Panel::Text))
            .child(open("open-light", "Light", Panel::Light))
            .child(open("open-settings", "Settings", Panel::Settings)),
    )
    .child(
        row()
            .w_full()
            .gap(8.0)
            .child(action("open-library", "Library", p).on_press(State::go_home))
            .child(action("open-activity", "Reading activity", p).on_press(State::open_activity)),
    )
}

impl State {
    /// Minutes left in the chapter and the book, at the reader's own pace (P5), kept from
    /// jumping up while they read (P6).
    pub fn time_left(&self) -> Option<(f32, f32)> {
        let book = self.book.as_ref()?;
        let wpm = self.pace.get().unwrap_or_else(|| {
            let fiction = book.about.fiction;
            let wpm = self
                .shelf
                .as_ref()
                .map_or(pace::FICTION_WPM, |s| s.words_per_minute(&book.id, fiction));
            self.pace.set(Some(wpm));
            wpm
        });
        let (chapter, whole) = book.words_left();
        let (mut a, mut b) = self.left.get();
        let shown = (
            a.show(pace::minutes(chapter, wpm)),
            b.show(pace::minutes(whole, wpm)),
        );
        self.left.set((a, b));
        Some(shown)
    }
}

#[cfg(test)]
mod tests {
    use super::span;

    #[test]
    fn minutes_read_as_time() {
        assert_eq!(span(0.2), "1 min");
        assert_eq!(span(59.0), "59 min");
        assert_eq!(span(185.0), "3 h 5 min");
    }
}
