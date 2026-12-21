//! The screen you see when the app opens with no book.

use rune::{Align, Cx, El, col, row, text};

use crate::State;
use crate::style::{BODY, CAPTION, HEADLINE, color};

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let palette = s.theme.palette(cx.system_dark());
    let ink = color(palette.text);
    let muted = color(palette.muted);
    let [top, right, bottom, left] = cx.safe_area();

    let hint = if s.opened.is_some() {
        "Opening your book…"
    } else {
        "Tap an EPUB in My Files to start reading."
    };

    let mut page = col()
        .w_full()
        .h_full()
        .pt(24.0 + top)
        .pr(24.0 + right)
        .pb(24.0 + bottom)
        .pl(24.0 + left)
        .center()
        .gap(14.0)
        .fill(color(palette.page))
        .child(text("Folio").key("title").font(HEADLINE).color(ink))
        .child(
            text(hint)
                .key("hint")
                .font(BODY)
                .color(muted)
                .wrap()
                .align(Align::Center)
                .w_full(),
        );
    if let Some(url) = &s.opened {
        page = page.child(
            text(url.clone())
                .key("opened")
                .font(CAPTION)
                .color(muted)
                .wrap()
                .align(Align::Center)
                .w_full(),
        );
    }
    if s.shelf.is_some() {
        page = page.child(
            row()
                .key("home-activity")
                .mt(18.0)
                .h(48.0)
                .px(16.0)
                .center()
                .radius(24.0)
                .fill(ink.alpha(0.06))
                .role("button")
                .child(text("Reading activity").font(CAPTION).color(ink))
                .on_press(|s: &mut State| s.open_activity()),
        );
    }
    page
}
