//! The screen you see when the app opens with no book, with previously opened books underneath
//! the title as cards (DoD L8).

use rune::tok::TextStyle;
use rune::{Align, Color, Cx, El, ScrollSpec, col, el, row, text};

use crate::style::{BODY, CAPTION, HEADLINE, TABULAR, color};
use crate::{LibraryBook, State};

const SIDE: f32 = 20.0;

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let palette = s.theme.palette(cx.system_dark());
    let ink = color(palette.text);
    let muted = color(palette.muted);
    let [top, right, bottom, left] = cx.safe_area();

    if s.library.is_empty() {
        return empty_home(s, palette.page, ink, muted, [top, right, bottom, left]);
    }

    let mut page = col()
        .key("home")
        .w_full()
        .h_full()
        .pt(top + 20.0)
        .pr(right + SIDE)
        .pb(bottom + 20.0)
        .pl(left + SIDE)
        .gap(16.0)
        .fill(color(palette.page))
        .child(header(s.shelf.is_some(), ink));

    if let Some(url) = &s.opened {
        page = page.child(
            text(url.clone())
                .key("opened")
                .font(CAPTION)
                .color(muted)
                .wrap()
                .w_full(),
        );
    }

    let mut list = col().w_full().gap(10.0);
    for entry in &s.library {
        list = list.child(book_card(entry, ink, muted));
    }
    list = list.child(
        text("Tap an EPUB in My Files to add another book.")
            .key("hint")
            .font(CAPTION)
            .color(muted)
            .wrap()
            .align(Align::Center)
            .w_full()
            .pt(8.0),
    );

    page.child(
        col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(10.0)
            .child(
                text("Your books")
                    .font(TextStyle {
                        size: 12.0,
                        weight: 600.0,
                        ..CAPTION
                    })
                    .color(muted),
            )
            .child(
                col()
                    .key("library-list")
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .scroll(ScrollSpec::default())
                    .child(list),
            ),
    )
}

fn empty_home(
    s: &State,
    bg: folio_core::Rgb,
    ink: Color,
    muted: Color,
    [top, right, bottom, left]: [f32; 4],
) -> El {
    let hint = if s.opened.is_some() {
        "Opening your book…"
    } else {
        "Tap an EPUB in My Files to start reading."
    };

    let mut page = col()
        .key("home")
        .w_full()
        .h_full()
        .pt(24.0 + top)
        .pr(24.0 + right)
        .pb(24.0 + bottom)
        .pl(24.0 + left)
        .center()
        .gap(14.0)
        .fill(color(bg))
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
        page = page.child(activity_pill(ink).mt(18.0));
    }
    page
}

fn header(has_shelf: bool, ink: Color) -> El {
    let mut top = row()
        .w_full()
        .center_y()
        .gap(12.0)
        .child(text("Folio").key("title").font(HEADLINE).color(ink));
    top = top.child(el().grow(1.0));
    if has_shelf {
        top = top.child(activity_pill(ink));
    }
    top
}

fn activity_pill(ink: Color) -> El {
    row()
        .key("home-activity")
        .h(48.0)
        .px(16.0)
        .center()
        .radius(24.0)
        .fill(ink.alpha(0.06))
        .role("button")
        .child(text("Reading activity").font(CAPTION).color(ink))
        .on_press(|s: &mut State| s.open_activity())
}

fn book_card(entry: &LibraryBook, ink: Color, muted: Color) -> El {
    let id = entry.id.clone();
    let pct_label = match entry.percent {
        0 => "New".to_owned(),
        100 => "Done".to_owned(),
        p => format!("{p}%"),
    };
    let frac = f32::from(entry.percent.min(100)) / 100.0;
    let mut card = col()
        .key(format!("book-{}", entry.id))
        .w_full()
        .px(16.0)
        .py(14.0)
        .gap(6.0)
        .radius(16.0)
        .fill(ink.alpha(0.05))
        .border(1.0, ink.alpha(0.08))
        .role("button")
        .on_press(move |s: &mut State| s.open_library_book(&id))
        .child(
            row()
                .w_full()
                .gap(12.0)
                .child(
                    text(entry.title.clone())
                        .font(TextStyle {
                            size: 16.0,
                            weight: 600.0,
                            ..BODY
                        })
                        .color(ink)
                        .grow(1.0)
                        .shrink()
                        .wrap(),
                )
                .child(text(pct_label).font(TABULAR).color(muted)),
        );
    if !entry.author.is_empty() {
        card = card.child(
            text(entry.author.clone())
                .font(CAPTION)
                .color(muted)
                .wrap()
                .w_full(),
        );
    }
    card.child(
        row()
            .w_full()
            .h(2.0)
            .mt(4.0)
            .radius(1.0)
            .fill(ink.alpha(0.1))
            .child(el().h(2.0).radius(1.0).fill(ink.alpha(0.45)).grow(frac))
            .child(el().h(2.0).grow((1.0 - frac).max(0.0))),
    )
}
