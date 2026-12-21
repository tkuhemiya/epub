//! The reading screen: one page, edge to edge, tap zones, a thin progress bar (DoD N1, N5, I1).

use folio_core::{Face, Palette, ThemeMode};
use folio_doc::TextAlign;
use folio_layout::{Item, ItemKind, Layout};
use rune::tok::TextStyle;
use rune::{
    BackGestureEvent, Color, Cx, Drag, El, Family, Phase, SpanStyle, Tx, col, el, rich, row, text,
};

use crate::State;
use crate::book::Book;
use crate::measure::{base_style, baseline_shifts, runs, strike_ranges};
use crate::style::{CAPTION, TABULAR, color};
use crate::turn;

pub fn view(s: &State, book: &Book, cx: &mut Cx<State>) -> El {
    let palette = s.theme.palette(cx.system_dark());
    let ink = color(palette.text);
    let oled = palette.oled();
    let (width, height) = cx.window_size();
    let [top, _, bottom, _] = cx.safe_area();
    let settings = s.page_settings(width, height, top, bottom, cx.system_dark());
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
        })
        .on_back_gesture(|s: &mut State, ev, _| {
            if ev == BackGestureEvent::Committed {
                s.go_home();
            }
            true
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
                .transition(turn::arrive(s.last_move, oled));
            for (i, item) in page.items.iter().enumerate() {
                if let Some(e) = item_view(s, book, &layout, item, ink, palette) {
                    sheet = sheet.child(
                        e.key(format!("item-{i}"))
                            .absolute(left + item.x, column_top + drop + item.y),
                    );
                }
            }
            root = root.child(sheet).child_exit(turn::leave(s.last_move, oled));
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
        root = root.child(menu(s, book, palette, ink, width, height - bottom));
    }
    root
}

fn item_view(
    s: &State,
    book: &Book,
    layout: &Layout,
    item: &Item,
    ink: Color,
    palette: Palette,
) -> Option<El> {
    match &item.kind {
        ItemKind::Text { .. } => {
            let (paragraph, fragment) = layout.fragment(item)?;
            let shifts = baseline_shifts(paragraph, &fragment.spans);
            let runs = runs(paragraph, &fragment.spans, Some(ink));
            // T7: a justified line's spaces grow (or shrink) by what the line breaker chose.
            let spacing = fragment
                .spacing
                .iter()
                .map(|(r, pts)| SpanStyle::new(r.start, r.end).letter_spacing(*pts));
            let strikes: Vec<_> = strike_ranges(&fragment.spans)
                .into_iter()
                .map(|(a, b)| (a, b, Some(ink)))
                .collect();
            // A little slack so device-scale rounding never re-wraps a measured line.
            let mut e = rich(fragment.text, runs)
                .span_styles(spacing)
                .font(base_style(paragraph, s.typography.face))
                .color(ink)
                .w(item.width + 2.0)
                .strikes(strikes);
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
        ItemKind::Image { path, alt }
            if let Some(img) = s.images.as_ref().and_then(|c| book.image(path, &c.0)) =>
        {
            let label = if alt.is_empty() {
                "Image".to_owned()
            } else {
                alt.clone()
            };
            Some(
                el().size(item.width, item.height)
                    .radius(2.0)
                    .clip_rounded(2.0)
                    .pixels(img.pixels())
                    .opacity(if palette.oled() { 0.8 } else { 1.0 })
                    .role("image")
                    .label(label),
            )
        }
        ItemKind::Image { alt, .. } => Some(
            col()
                .size(item.width, item.height)
                .radius(6.0)
                .fill(ink.alpha(0.06))
                .center()
                .role("image")
                .label(if alt.is_empty() {
                    "Image".to_owned()
                } else {
                    alt.clone()
                })
                .child(
                    text(if alt.is_empty() {
                        "Image".to_owned()
                    } else {
                        alt.clone()
                    })
                    .font(CAPTION)
                    .color(color(palette.muted)),
                ),
        ),
        ItemKind::Rule => Some(
            el().size(item.width, 1.0)
                .offset(0.0, item.height / 2.0)
                .fill(ink.alpha(0.25)),
        ),
    }
}

/// 48 dp hit target around a 38 dp pill, so the look stays the same.
fn chip(key: String, label: El, selected: bool, ink: Color) -> El {
    row()
        .key(key)
        .h(48.0)
        .center()
        .role("button")
        .a11y_selected(selected)
        .child(
            row()
                .h(38.0)
                .px(14.0)
                .center()
                .radius(19.0)
                .fill(if selected {
                    ink.alpha(0.16)
                } else {
                    ink.alpha(0.05)
                })
                .child(label),
        )
}

/// A theme swatch painted in that theme's page and text colours, with a ring when selected.
fn theme_chip(key: &'static str, label: &'static str, mode: ThemeMode, selected: bool) -> El {
    let pal = mode.palette(false);
    let fill = color(pal.page);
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
                .fill(fill)
                .border(ring, ring_ink)
                .child(text(label).font(CAPTION).color(ink)),
        )
}

fn chapter_line(book: &Book) -> String {
    let percent = (book.progress() * 100.0).round();
    book.chapters
        .get(book.at.chapter)
        .and_then(|c| c.title.as_deref())
        .filter(|t| !t.is_empty())
        .map_or_else(
            || {
                format!(
                    "Chapter {} of {} · {percent}%",
                    book.at.chapter + 1,
                    book.chapters.len()
                )
            },
            |title| format!("{title} · {percent}%"),
        )
}

fn theme_row(s: &State) -> El {
    let mut themes = row().gap(8.0);
    for (key, label, mode) in [
        ("theme-light", "Light", ThemeMode::Light),
        ("theme-sepia", "Sepia", ThemeMode::Sepia),
        ("theme-dark", "Dark", ThemeMode::Dark),
        ("theme-night", "Night", ThemeMode::Night),
    ] {
        themes = themes.child(
            theme_chip(key, label, mode, s.theme == mode)
                .on_press(move |s: &mut State| s.set_theme(mode)),
        );
    }
    themes
}

fn face_grid(s: &State, ink: Color) -> El {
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
                .on_press(move |s: &mut State| s.set_face(face)),
            );
        }
        faces = faces.child(line);
    }
    faces
}

fn menu(s: &State, book: &Book, palette: Palette, ink: Color, width: f32, bottom: f32) -> El {
    let height = 400.0;
    let chapter = chapter_line(book);
    let muted = color(palette.muted);
    let sheet = color(palette.sheet());
    // A small heading over each group keeps theme, font and the activity button apart.
    let heading = |label: &str| {
        text(label.to_owned())
            .font(TextStyle {
                size: 12.0,
                weight: 600.0,
                ..CAPTION
            })
            .color(muted)
    };
    let action_btn = |key: &'static str, label: &'static str| {
        row()
            .key(key)
            .grow(1.0)
            .h(48.0)
            .center()
            .radius(24.0)
            .border(1.0, ink.alpha(0.18))
            .role("button")
            .child(text(label).font(CAPTION).color(ink))
    };
    let actions = row()
        .w_full()
        .gap(10.0)
        .child(action_btn("open-library", "Library").on_press(State::go_home))
        .child(action_btn("open-activity", "Reading activity").on_press(State::open_activity));
    col()
        .key("menu")
        .absolute(0.0, bottom - height)
        .size(width, height)
        .corners([20.0, 20.0, 0.0, 0.0])
        .clip_corners([20.0, 20.0, 0.0, 0.0])
        .fill(sheet)
        .px(24.0)
        .py(16.0)
        .gap(16.0)
        .border(1.0, ink.alpha(0.12))
        .on_back_gesture(|s: &mut State, ev, _| {
            if ev == BackGestureEvent::Committed {
                s.menu = false;
            }
            true
        })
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
                .child(text(chapter).key("menu-chapter").font(TABULAR).color(muted)),
        )
        .child(col().gap(8.0).child(heading("Theme")).child(theme_row(s)))
        .child(
            col()
                .gap(8.0)
                .child(heading("Font"))
                .child(face_grid(s, ink)),
        )
        .child(el().w_full().h(1.0).fill(ink.alpha(0.1)))
        .child(actions)
}
