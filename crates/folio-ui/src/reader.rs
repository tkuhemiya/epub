//! The reading screen: one page edge to edge, or a scrolled chapter, with whatever is over it
//! (DoD N1, N5, I1).

use std::rc::Rc;

use folio_doc::Chapter;
use folio_layout::{ItemKind, Layout, Settings};
use rune::{
    Anim, BackGestureEvent, Curve, Cx, Drag, Easing, El, GrowthSpec, Phase, ScrollPos, ScrollSpec,
    Transition, Tx, col, el, row, text,
};

use crate::flow::{SCROLL, TURNSTILE};
use crate::page::Canvas;
use crate::state::State;
use crate::style::{CAPTION, TABULAR, color};
use crate::widgets::{Paint, action};
use crate::{Book, Panel, menu, notes, sheets, turn};

/// How far the page behind the menu goes out of focus, in points: past where words can be read.
const BLUR: f32 = 10.0;
/// How much of the blurred page is left over the page colour.
const FAINT: f32 = 0.7;
/// How long a page says its number after a turn, in milliseconds, and how long it takes to go.
const NUMBER_MS: i64 = 2_500;
const NUMBER_FADES: Curve = Curve::tween(0.6, Easing::EASE_OUT);

/// Width of the strip along the edge where a vertical swipe sets the brightness (V7).
const EDGE: f32 = 28.0;

pub fn view(s: &State, book: &Book, cx: &mut Cx<State>) -> El {
    let palette = s.look.theme.palette(cx.system_dark());
    let paint = Paint::new(palette);
    let (width, height) = cx.window_size();
    let [top, _, bottom, _] = cx.safe_area();
    let settings = s.page_settings(width, height, top, bottom);
    let settings = under_keyboard(s, book, &settings).unwrap_or(settings);

    let mut root = el()
        .key("reader")
        .w_full()
        .h_full()
        .fill(color(palette.page))
        .on_back_gesture(|s: &mut State, ev, _| {
            if ev == BackGestureEvent::Committed {
                s.go_home();
            }
            true
        });
    if !settings.scroll {
        let page = settings.geometry;
        root = touched(root).on_drag(move |s: &mut State, d: &mut Drag, _tx: &mut Tx| {
            let began = d.window_point()[1] - d.dy;
            if d.phase == Phase::Up && !d.cancelled() && turn::swipeable(began, &page) {
                s.swipe(d.dx, d.dy);
            }
        });
    }

    // The page goes out of focus under the menu, except under the sheets that change it, to show
    // what they do. It is the page that blurs and not a pane over it: that would copy what is
    // already drawn, and the Galaxy A12's driver never makes the copy (see `WholeFrames`). It blurs
    // at once, under the fading sheet: a blur that grows is worked out again for every frame, and
    // the A12 drops half of them.
    let behind = (s.menu || s.panel.is_some()) && !s.panel.is_some_and(sheets::previews);
    let mut paper = el()
        .key("paper")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .blur(if behind { BLUR } else { 0.0 })
        .blur_motion(Anim::INSTANT)
        .opacity(if behind { FAINT } else { 1.0 });
    if let (Some(layout), Some(content)) = (
        book.layout(book.at.chapter, &settings),
        book.chapter(book.at.chapter),
    ) {
        let canvas = Canvas::new(s, book, &content, &settings, paint);
        paper = if settings.scroll {
            paper.child(scroll(s, &canvas, &layout, &settings))
        } else {
            let now = cx.unix_ms();
            if !s.bare_page() {
                book.covered(now);
            } else if let Some(later) = book.get_ready(&layout, &settings, now) {
                cx.wake_at_unix(later);
            }
            page(paper, &canvas, &layout, &settings)
        };
    }
    if s.prefs.controls.show_progress {
        if settings.scroll {
            // Scrolled text runs to the foot of the screen, and would run through the bar.
            let top = height - settings.geometry.inset_bottom + 6.0;
            paper = paper.child(
                el().key("progress-ground")
                    .absolute(0.0, top)
                    .size(width, height - top)
                    .fill(color(paint.palette.page)),
            );
        }
        paper = paper.children(progress(book, &settings, paint));
        paper = paper.children(page_number(s, book, &settings, paint, cx));
    }
    root = root.child(paper).child(brightness_edge(s, &settings));
    overlays(root, s, book, paint, cx)
}

/// The settings the page keeps while someone types. The keyboard makes the window shorter; laying
/// the chapter out again for that would change the page under a note, and take a while.
fn under_keyboard(s: &State, book: &Book, now: &Settings) -> Option<Settings> {
    let typing = s.note.is_some() || s.panel == Some(Panel::Search);
    let kept = book.last_settings().filter(|_| typing)?;
    let shorter = now.geometry.height < kept.geometry.height;
    let same_width = now.geometry.width.to_bits() == kept.geometry.width.to_bits();
    let same_text = Settings {
        geometry: kept.geometry,
        ..*now
    } == kept;
    (shorter && same_width && same_text).then_some(kept)
}

fn overlays(mut root: El, s: &State, book: &Book, paint: Paint, cx: &mut Cx<State>) -> El {
    let (width, height) = cx.window_size();
    let [_, _, bottom, _] = cx.safe_area();
    if s.offers_way_back() && s.bare_page() {
        root = root.child(way_back(paint, height - bottom));
    }
    if let Some(selection) = s.selection.filter(|sel| !sel.dragging) {
        root = root.child(notes::toolbar(selection, paint, cx));
    }
    if let Some(panel) = s.panel {
        root = root.child(sheets::view(s, panel, paint, cx));
    } else if s.menu {
        root = root.child(menu::view(s, book, paint, cx));
    }
    if let Some(popup) = &s.popup {
        root = root.child(notes::popup(s, book, popup, paint, cx));
    }
    if let Some(note) = &s.note {
        root = root.children(notes::editor(book, note, paint, cx));
    }
    if s.dimming.is_some() {
        root = root.child(brightness_label(s, paint, width));
    }
    root
}

fn page(paper: El, canvas: &Canvas<'_>, layout: &Layout, settings: &Settings) -> El {
    let (s, book) = (canvas.s, canvas.book);
    let oled = canvas.paint.palette.oled();
    let index = layout.page_of(book.at.pos);
    let Some(page) = layout.pages.get(index) else {
        return paper;
    };
    // A page holding a single image (a cover, a plate) shows it centred.
    let drop = match page.items.as_slice() {
        [item] if matches!(item.kind, ItemKind::Image { .. }) => {
            ((settings.column_height() - item.height) / 2.0).max(0.0)
        }
        _ => 0.0,
    };
    // N2: the page is one sheet keyed by where it is in the book, so a turn swaps sheets
    // instead of morphing each line into the line that replaces it.
    let mut sheet = el()
        .key(format!("page-{}-{index}", book.at.chapter))
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .transition(turn::arrive(s.last_move, oled));
    let (left, top) = (settings.side_margin(), settings.geometry.inset_top + drop);
    for (i, item) in page.items.iter().enumerate() {
        if let Some(e) = canvas.item(layout, item) {
            sheet = sheet.child(
                e.key(format!("item-{i}"))
                    .absolute(left + item.x, top + item.y),
            );
        }
    }
    // The old page goes at once, so the first frame after a touch is the new one (Q2).
    paper.child(sheet).child_exit_motion(Anim::INSTANT)
}

/// Items that share a stretch of the page's height: a table row, a picture and the text beside
/// it. Each band is a row of the scrolled list, so only the ones near the screen are built.
fn bands(layout: &Layout) -> Vec<(std::ops::Range<usize>, f32, f32)> {
    let items = layout.pages.first().map_or(&[][..], |p| p.items.as_slice());
    let mut out: Vec<(std::ops::Range<usize>, f32, f32)> = Vec::new();
    let mut bottom = 0.0_f32;
    for (i, item) in items.iter().enumerate() {
        match out.last_mut() {
            Some(band) if item.y < bottom - 0.01 => band.0.end = i + 1,
            _ => out.push((i..i + 1, item.y, 0.0)),
        }
        bottom = bottom.max(item.y + item.height);
    }
    // A band reaches to the next one's top, so gaps between blocks belong to one of them.
    let tops: Vec<f32> = out.iter().skip(1).map(|b| b.1).collect();
    for (i, band) in out.iter_mut().enumerate() {
        band.2 = tops.get(i).copied().unwrap_or(bottom) - band.1;
    }
    out
}

/// A chapter in one scroll (N1), with a way to its neighbours at either end.
fn scroll(s: &State, canvas: &Canvas<'_>, layout: &Rc<Layout>, settings: &Settings) -> El {
    let book = canvas.book;
    let bands = Rc::new(bands(layout));
    let lead = s.scroll_lead(settings);
    let tail = settings.geometry.inset_bottom + TURNSTILE * 1.5;
    let count = bands.len() + 2;
    let heights = Rc::clone(&bands);
    let row_height = move |_: &State, i: usize| match i.checked_sub(1) {
        None => lead,
        Some(i) => heights.get(i).map_or(tail, |b| b.2),
    };
    let chapter = book.at.chapter;
    let first = chapter == 0;
    let last = chapter + 1 >= book.chapter_count();
    let (layout, settings, paint) = (Rc::clone(layout), *settings, canvas.paint);
    let build = move |s: &State, i: usize| {
        let end = |key, label, forward| {
            row().w_full().px(settings.side_margin()).center().child(
                action(key, label, paint).on_press(move |s: &mut State| s.next_chapter(forward)),
            )
        };
        let Some(i) = i.checked_sub(1) else {
            let top = el().w_full().h(settings.geometry.inset_top);
            let mut lead = col().w_full().h(lead).child(top);
            if !first {
                lead = lead.child(end("scroll-previous", "Previous chapter", false));
            }
            return lead;
        };
        let Some((items, top, height)) = bands.get(i) else {
            let foot = col().w_full().h(tail).pt(TURNSTILE / 3.0);
            return if last {
                foot.center().child(
                    text("The end")
                        .key("scroll-end")
                        .font(CAPTION)
                        .color(paint.muted),
                )
            } else {
                foot.child(end("scroll-next", "Next chapter", true))
            };
        };
        let mut band = el().w_full().h(*height);
        let Some(book) = &s.book else { return band };
        let content: Rc<Chapter> = book.chapter(chapter).unwrap_or_default();
        let canvas = Canvas::new(s, book, &content, &settings, paint);
        let placed = layout.pages.first().map_or(&[][..], |p| p.items.as_slice());
        for (n, item) in placed.iter().enumerate().take(items.end).skip(items.start) {
            if let Some(e) = canvas.item(&layout, item) {
                band = band.child(
                    e.key(format!("item-{n}"))
                        .absolute(settings.side_margin() + item.x, item.y - top),
                );
            }
        }
        band
    };
    col()
        .key(SCROLL)
        .w_full()
        .h_full()
        .scroll(ScrollSpec::default())
        .on_scroll_offset_state(|s: &mut State, at: ScrollPos, tx: &mut Tx| {
            s.scrolled(at.offset[1], tx);
        })
        // The text takes the touches, not what holds it: a finger that starts to scroll lets go
        // of what is inside the scroller, but would still count as a tap on anything around it.
        .child(
            touched(col())
                .key(format!("chapter-{chapter}"))
                .w_full()
                .min_h(settings.geometry.height)
                .growth(GrowthSpec::default())
                .virtual_rows(count, 80.0, |_, i| format!("band-{i}").into(), build)
                .virtual_row_heights(row_height),
        )
}

/// Taps (I1) and holding to select (H1) on the page. Places are the window's, since scrolled text
/// moves under it.
fn touched(page: El) -> El {
    page.on_press(|s: &mut State, tx: &mut Tx| {
        if let Some(p) = tx.press_point() {
            s.tap(p.window_x, p.window_y);
        }
    })
    .on_long_press_drag(|s: &mut State, d: &mut Drag, _tx: &mut Tx| {
        let [x, y] = d.window_point();
        match d.phase {
            Phase::Down => s.begin_selection(x, y),
            Phase::Move => s.extend_selection(x, y),
            Phase::Up => s.end_selection(),
        }
    })
}

fn progress_line(settings: &Settings) -> f32 {
    settings.geometry.height - settings.geometry.inset_bottom + 14.0
}

/// N5: which page of the chapter this is, in the middle of the progress line. It comes with a turn
/// and goes by itself; after that the page is still again (Q1).
fn page_number(
    s: &State,
    book: &Book,
    settings: &Settings,
    paint: Paint,
    cx: &mut Cx<State>,
) -> Option<El> {
    const HEIGHT: f32 = 20.0;
    if !s.moved || settings.scroll {
        return None;
    }
    let layout = book.layout(book.at.chapter, settings)?;
    let (page, pages) = (layout.page_of(book.at.pos) + 1, layout.pages.len());
    let now = cx.unix_ms();
    let until = book.still_since(now).saturating_add(NUMBER_MS);
    let shown = now < until;
    if shown {
        cx.wake_at_unix(until);
    }
    let label = row()
        .h(HEIGHT)
        .px(10.0)
        .center()
        .fill(color(paint.palette.page))
        .child(
            text(format!("{page} of {pages} in chapter"))
                .key("page-number-text")
                .font(TABULAR)
                .color(paint.muted),
        );
    Some(
        row()
            .key("page-number")
            .absolute(
                settings.side_margin(),
                progress_line(settings) + 1.0 - HEIGHT / 2.0,
            )
            .size(settings.column_width(), HEIGHT)
            .center()
            .opacity(if shown { 1.0 } else { 0.0 })
            // There with the page it belongs to, not after it.
            .transition(Transition::none())
            .opacity_motion(if shown {
                Anim::INSTANT
            } else {
                Anim::from(NUMBER_FADES)
            })
            .inert()
            .child(label),
    )
}

/// N5: a thin bar, quiet enough to ignore, and hideable.
fn progress(book: &Book, settings: &Settings, paint: Paint) -> [El; 2] {
    let (left, width) = (settings.side_margin(), settings.column_width());
    let y = progress_line(settings);
    let bar = |key: &'static str, w: f32, alpha: f32| {
        el().key(key)
            .absolute(left, y)
            .size(w, 2.0)
            .radius(1.0)
            .fill(paint.ink.alpha(alpha))
    };
    [
        bar("progress-track", width, 0.1),
        bar("progress", (width * book.progress()).max(2.0), 0.4),
    ]
}

/// One tap back to where the last jump came from (N6).
fn way_back(paint: Paint, bottom: f32) -> El {
    row()
        .key("jump-back")
        .absolute(16.0 + EDGE, bottom - 104.0)
        .h(48.0)
        .px(18.0)
        .center()
        .radius(24.0)
        .fill(paint.sheet)
        .border(1.0, paint.ink.alpha(0.18))
        .role("button")
        .child(text("← Back").font(CAPTION).color(paint.ink))
        .on_press(State::jump_back)
}

/// V7: a swipe up or down the left edge sets the brightness. A tap there is a tap on the page.
/// The ends of the edge are left to the phone's own swipes, like the rest of the page's.
fn brightness_edge(s: &State, settings: &Settings) -> El {
    let page = settings.geometry;
    let height = page.height;
    let strip = el()
        .key("brightness-edge")
        .absolute(0.0, page.inset_top)
        .size(EDGE, turn::foot(&page) - page.inset_top);
    if !s.bare_page() {
        return strip.inert();
    }
    strip
        .on_press(|s: &mut State, tx: &mut Tx| {
            if let Some(p) = tx.press_point() {
                s.tap(p.window_x, p.window_y);
            }
        })
        .on_drag(move |s: &mut State, d: &mut Drag, _tx: &mut Tx| {
            if d.cancelled() {
                s.dimming = None;
            } else {
                s.dim(d.dx, d.dy, height, d.phase == Phase::Up);
            }
        })
}

fn brightness_label(s: &State, paint: Paint, width: f32) -> El {
    let level = s.prefs.light.brightness.unwrap_or(1.0) * 100.0;
    row()
        .key("brightness")
        .absolute(width / 2.0 - 80.0, 96.0)
        .size(160.0, 44.0)
        .center()
        .radius(22.0)
        .fill(paint.sheet)
        .border(1.0, paint.ink.alpha(0.18))
        .inert()
        .child(
            text(format!("Brightness {level:.0}%"))
                .font(CAPTION)
                .color(paint.ink),
        )
}
