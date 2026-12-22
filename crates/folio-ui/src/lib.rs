//! Folio's screens, as Rune views. Under `rune dev`, edits to function bodies here patch live.

mod activity;
mod book;
mod files;
mod find;
mod flow;
mod fonts;
mod home;
mod look;
mod measure;
mod menu;
mod notes;
mod options;
mod page;
mod place;
mod reader;
mod select;
mod sheets;
mod shelf;
mod state;
mod style;
mod turn;
mod widgets;

use rune::{Align, BlendMode, Cx, El, el, text};

use crate::style::{CAPTION, color, multiplier};

pub use activity::Activity;
pub use book::{About, Book, ChapterLoader, Heading, Resources, Spot, Turn};
pub use find::Hit;
pub use flow::Popup;
pub use fonts::{FAMILIES, FONTS, as_in_a_window, char_width, import_face, measuring_fonts};
pub use measure::RuneMeasure;
pub use select::{NoteEdit, Selection};
pub use shelf::{Export, Import, LibraryBook, PageSeen, Shelf};
pub use state::{Browse, Images, MM_PER_POINT, Panel, Search, State, clock, setup};
pub use turn::PageMove;

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let page = if let Some(a) = &s.activity {
        activity::view(s, a, cx)
    } else {
        match &s.book {
            Some(book) => reader::view(s, book, cx),
            None => home::view(s, cx),
        }
    };
    let mut root = el().w_full().h_full().child(page);
    if let Some(msg) = s.open_error.as_deref() {
        root = root.child(message(s, msg, cx));
    }
    if let Some(filter) = light_filter(s, cx) {
        root = root.child(filter);
    }
    root
}

/// A line for the reader over whatever is showing, until it is tapped.
fn message(s: &State, msg: &str, cx: &mut Cx<State>) -> El {
    let (width, height) = cx.window_size();
    let [_, right, bottom, left] = cx.safe_area();
    let palette = s.look.theme.palette(cx.system_dark());
    text(msg.to_owned())
        .key("open-error")
        .font(CAPTION)
        .color(color(palette.text))
        .wrap()
        .align(Align::Center)
        .w((width - left - right - 48.0).max(0.0))
        .py(12.0)
        .px(16.0)
        .radius(20.0)
        .fill(color(palette.sheet()))
        .border(1.0, color(palette.text).alpha(0.14))
        .absolute(left + 24.0, height - bottom - 110.0)
        .on_press(|s: &mut State| s.open_error = None)
}

/// Warmth, dimming and bedtime (DoD V5–V8): one multiply over everything the app draws. Nothing
/// at all when they're off.
fn light_filter(s: &State, cx: &mut Cx<State>) -> Option<El> {
    let now = cx.unix_ms();
    let clock = clock(now);
    if let Some(secs) = s.prefs.light.schedule.next_change(clock) {
        cx.wake_at_unix(now.saturating_add(state::whole_ms(secs)));
    }
    let filter = s.prefs.light.filter(clock);
    let plain = filter.iter().all(|c| *c > 0.999);
    (!plain).then(|| {
        el().key("light-filter")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .fill(multiplier(filter))
            .blend_mode(BlendMode::Multiply)
            .inert()
    })
}

#[cfg(test)]
mod activity_tests;
#[cfg(test)]
mod home_tests;
#[cfg(test)]
mod kit;
#[cfg(test)]
mod mark_tests;
#[cfg(test)]
mod nav_tests;
#[cfg(test)]
mod reader_tests;
#[cfg(test)]
mod setting_tests;
#[cfg(test)]
mod tests;
