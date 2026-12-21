//! The screen you see when the app opens with no book.

use rune::{Cx, El, col, text};

use crate::State;
use crate::style::{BODY, CAPTION, HEADLINE, color};

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let palette = s.theme.palette(cx.system_dark());
    let ink = color(palette.text);
    let muted = ink.alpha(0.62);
    let [top, right, bottom, left] = cx.safe_area();
    let (width, _) = cx.window_size();
    let hint_w = (width - left - right - 48.0).max(0.0);

    let hint = if let Some(err) = &s.open_error {
        err.as_str()
    } else if s.opened.is_some() {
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
        .gap(12.0)
        .fill(color(palette.page))
        .child(text("Folio").key("title").font(HEADLINE).color(ink))
        .child(
            text(hint)
                .key("hint")
                .font(BODY)
                .color(muted)
                .wrap()
                .w(hint_w),
        );
    if let Some(url) = &s.opened {
        page = page.child(text(url.clone()).key("opened").font(CAPTION).color(muted));
    }
    page
}
