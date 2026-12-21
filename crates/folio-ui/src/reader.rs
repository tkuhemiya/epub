//! The reading screen: one page, edge to edge, tap zones, a thin progress bar (DoD N1, N5, I1).

use folio_core::{Face, ThemeMode};
use folio_doc::TextAlign;
use folio_layout::{Item, ItemKind, Layout};
use rune::tok::TextStyle;
use rune::{Color, Cx, Drag, El, Family, Phase, Tx, col, el, rich, row, text};

use crate::State;
use crate::book::Book;
use crate::measure::{base_style, baseline_shifts, runs};
use crate::style::{CAPTION, color};
use crate::turn;

pub fn view(s: &State, book: &Book, cx: &mut Cx<State>) -> El {
    let palette = s.theme.palette(cx.system_dark());
    let ink = color(palette.text);
    let (width, height) = cx.window_size();
    let [top, _, bottom, _] = cx.safe_area();
    let settings = s.page_settings(width, height, top, bottom);
    let left = settings.side_margin();
    let column_top = settings.geometry.inset_top;

    let mut root = el()
        .key("reader")
        .w_full()
        .h_full()
        .fill(color(palette.page))
        .on_press(|s: &mut State, tx: &mut Tx| {
            if let Some(p) = tx.press_point() {
                s.tap(p.x, p.y);
            }
        })
        .on_drag(|s: &mut State, d: &mut Drag, _tx: &mut Tx| {
            if d.phase == Phase::Up && !d.cancelled() {
                s.swipe(d.dx, d.dy);
            }
        });

    if let Some(layout) = book.layout(book.at.chapter, &settings) {
        let page = layout.page_of(book.at.pos);
        if let Some(sheet_page) = layout.pages.get(page) {
            let page_index = page;
            let page = sheet_page;
            // A page holding a single image (a cover, a plate) shows it centred.
            let lone_image = matches!(page.items.as_slice(), [item] if matches!(item.kind, ItemKind::Image { .. }));
            let drop = if lone_image {
                page.items.first().map_or(0.0, |i| {
                    ((settings.column_height() - i.height) / 2.0).max(0.0)
                })
            } else {
                0.0
            };
            // N2: the page is one sheet keyed by where it is in the book, so a turn swaps sheets
            // instead of morphing each line into the line that replaces it.
            let mut sheet = el()
                .key(format!("page-{}-{page_index}", book.at.chapter))
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .transition(turn::arrive(s.last_move));
            for (i, item) in page.items.iter().enumerate() {
                if let Some(e) = item_view(s, book, &layout, item, ink) {
                    sheet = sheet.child(
                        e.key(format!("item-{i}"))
                            .absolute(left + item.x, column_top + drop + item.y),
                    );
                }
            }
            root = root.child(sheet).child_exit(turn::leave(s.last_move));
        }
    }

    // N5: a thin bar, quiet enough to ignore.
    let bar = settings.column_width();
    let bar_y = height - settings.geometry.inset_bottom + 14.0;
    root = root
        .child(
            el().key("progress-track")
                .absolute(left, bar_y)
                .size(bar, 2.0)
                .radius(1.0)
                .fill(ink.alpha(0.1)),
        )
        .child(
            el().key("progress")
                .absolute(left, bar_y)
                .size((bar * book.progress()).max(2.0), 2.0)
                .radius(1.0)
                .fill(ink.alpha(0.4)),
        );

    if s.menu {
        // The page behind the menu goes soft, so the menu reads as on top of the book.
        let page = color(palette.page);
        root = root.child(
            el().key("menu-scrim")
                .absolute(0.0, 0.0)
                .size(width, height)
                .backdrop_blur(6.0)
                .fill(page.alpha(0.3)),
        );
        root = root.child(menu(
            s,
            book,
            ink,
            color(palette.page),
            width,
            height - bottom,
        ));
    }
    root
}

fn item_view(s: &State, book: &Book, layout: &Layout, item: &Item, ink: Color) -> Option<El> {
    match &item.kind {
        ItemKind::Text { .. } => {
            let (paragraph, content, spans) = layout.fragment(item)?;
            let shifts = baseline_shifts(paragraph, &spans);
            let runs = runs(paragraph, &spans, Some(ink));
            // A little slack so device-scale rounding never re-wraps a measured line.
            let mut e = rich(content, runs)
                .font(base_style(paragraph, s.typography.face))
                .color(ink)
                .w(item.width + 2.0);
            e = match paragraph.align {
                TextAlign::Center => e.align(rune::Align::Center),
                TextAlign::End => e.align(rune::Align::End),
                TextAlign::Start | TextAlign::Justify => e,
            };
            for (range, shift) in shifts {
                e = e.span_baseline_offset(range, shift);
            }
            Some(e)
        }
        ItemKind::Image { path, .. }
            if let Some(img) = s.images.as_ref().and_then(|c| book.image(path, &c.0)) =>
        {
            Some(
                el().size(item.width, item.height)
                    .radius(2.0)
                    .clip_rounded(2.0)
                    .pixels(img.pixels()),
            )
        }
        ItemKind::Image { alt, .. } => Some(
            col()
                .size(item.width, item.height)
                .radius(6.0)
                .fill(ink.alpha(0.06))
                .center()
                .child(
                    text(if alt.is_empty() {
                        "Image".to_owned()
                    } else {
                        alt.clone()
                    })
                    .font(CAPTION)
                    .color(ink.alpha(0.5)),
                ),
        ),
        ItemKind::Rule => Some(
            el().size(item.width, 1.0)
                .offset(0.0, item.height / 2.0)
                .fill(ink.alpha(0.25)),
        ),
    }
}

/// A rounded choice in the menu, filled when selected.
fn chip(key: String, label: El, selected: bool, ink: Color) -> El {
    row()
        .key(key)
        .h(38.0)
        .px(14.0)
        .center()
        .radius(19.0)
        .fill(if selected {
            ink.alpha(0.16)
        } else {
            ink.alpha(0.05)
        })
        .child(label)
}

fn menu(s: &State, book: &Book, ink: Color, page: Color, width: f32, bottom: f32) -> El {
    let height = 372.0;
    let percent = (book.progress() * 100.0).round();
    let chapter = format!(
        "Chapter {} of {} · {percent}%",
        book.at.chapter + 1,
        book.chapters.len()
    );
    let mut themes = row().gap(8.0);
    for (key, label, mode) in [
        ("theme-light", "Light", ThemeMode::Light),
        ("theme-sepia", "Sepia", ThemeMode::Sepia),
        ("theme-dark", "Dark", ThemeMode::Dark),
        ("theme-night", "Night", ThemeMode::Night),
    ] {
        let label = text(label).font(CAPTION).color(ink);
        themes = themes.child(
            chip(key.to_owned(), label, s.theme == mode, ink)
                .on_press(move |s: &mut State| s.theme = mode),
        );
    }
    // DoD T11: each face named in itself, at Inter's x-height so they look the same size (T3).
    let caption_x = CAPTION.size * crate::fonts::x_height(folio_core::Face::Inter);
    let mut faces = col().gap(8.0);
    for three in Face::ALL.chunks(3) {
        let mut line = row().gap(8.0);
        for &face in three {
            let style = TextStyle {
                family: Family::Named(face.family()),
                size: caption_x / crate::fonts::x_height(face),
                ..CAPTION
            };
            let label = text(face.label()).font(style).color(ink);
            line = line.child(
                chip(
                    format!("face-{}", face.id()),
                    label,
                    s.typography.face == face,
                    ink,
                )
                .on_press(move |s: &mut State| s.typography.face = face),
            );
        }
        faces = faces.child(line);
    }
    let muted = ink.alpha(0.6);
    // A small heading over each group keeps theme, font and the activity button apart.
    let heading = |label: &str| {
        text(label.to_owned())
            .font(TextStyle {
                size: 12.0,
                weight: 600.0,
                ..CAPTION
            })
            .color(ink.alpha(0.5))
    };
    let activity = row()
        .key("open-activity")
        .w_full()
        .h(44.0)
        .center()
        .radius(22.0)
        .border(1.0, ink.alpha(0.18))
        .child(text("Reading activity").font(CAPTION).color(ink))
        .on_press(|s: &mut State| s.open_activity());
    col()
        .key("menu")
        .absolute(0.0, bottom - height)
        .size(width, height)
        .fill(page)
        .px(24.0)
        .py(16.0)
        .gap(16.0)
        .border(1.0, ink.alpha(0.12))
        .child(
            col()
                .gap(4.0)
                .child(
                    text(book.title.clone())
                        .key("menu-title")
                        .font(TextStyle {
                            weight: 600.0,
                            ..CAPTION
                        })
                        .color(ink),
                )
                .child(text(chapter).font(CAPTION).color(muted)),
        )
        .child(col().gap(8.0).child(heading("Theme")).child(themes))
        .child(col().gap(8.0).child(heading("Font")).child(faces))
        .child(el().w_full().h(1.0).fill(ink.alpha(0.1)))
        .child(activity)
}
