//! Sheets over the lower part of the screen, and the ones that go somewhere: contents (DoD L1),
//! search (N8), and highlights and notes (H1).

use std::borrow::Cow;

use rune::{BackGestureEvent, Cx, El, GrowthSpec, ScrollSpec, Tx, col, el, row, text, text_input};

use crate::find::{Hit, MOST};
use crate::state::{Panel, State};
use crate::style::{CAPTION, color};
use crate::widgets::{CLOSE, LABEL, Paint, TITLE, action, icon_button};
use crate::{Book, Export, Import, files, look, options};

/// Sheets stop widening here, so controls stay within reach on a wide screen.
pub const WIDEST: f32 = 480.0;
pub const SIDE: f32 = 20.0;

/// Sheets that change the page and leave it in view.
pub fn previews(panel: Panel) -> bool {
    matches!(panel, Panel::Text | Panel::Colours | Panel::Light)
}

/// A sheet against the bottom edge, as tall as what's in it. It takes the taps that land on it.
pub fn frame(key: &'static str, p: Paint, cx: &mut Cx<State>) -> El {
    let (width, height) = cx.window_size();
    let [top, _, bottom, _] = cx.safe_area();
    let keyboard = cx.keyboard_inset();
    let w = width.min(WIDEST);
    let left = (width - w) / 2.0;
    col()
        .key(key)
        .pin(Some(left), None, Some(left), Some(keyboard))
        .max_h(height - top - keyboard - 24.0)
        .corners([20.0, 20.0, 0.0, 0.0])
        .clip_corners([20.0, 20.0, 0.0, 0.0])
        .fill(p.sheet)
        .border(1.0, p.ink.alpha(0.12))
        .pt(16.0)
        .pb(16.0 + if keyboard > 0.0 { 0.0 } else { bottom })
        .on_press(|_: &mut State| {})
}

/// A sheet with a title, a way to close it, and a body that scrolls when it has to.
fn titled(panel: Panel, p: Paint, cx: &mut Cx<State>, body: El) -> El {
    let (key, title) = match panel {
        Panel::Contents => ("contents", "Contents"),
        Panel::Search => ("search", "Search"),
        Panel::Notes => ("notes", "Highlights and notes"),
        Panel::Text => ("text", "Text"),
        Panel::Colours => ("colours", "Your colours"),
        Panel::Light => ("light", "Light"),
        Panel::Settings => ("settings", "Settings"),
    };
    let (_, height) = cx.window_size();
    // Half the screen for what you want to watch change, more for lists.
    let share = if previews(panel) { 0.5 } else { 0.72 };
    let room = (height - cx.keyboard_inset()) * share;
    let tall = matches!(panel, Panel::Contents | Panel::Search | Panel::Notes);
    let body = if tall {
        body.h(room)
    } else {
        body.max_h(room).scroll(ScrollSpec::default())
    };
    frame(key, p, cx)
        .on_back_gesture(|s: &mut State, ev, _| {
            if ev == BackGestureEvent::Committed {
                s.close_panel();
            }
            true
        })
        .child(
            row()
                .w_full()
                .h(48.0)
                .pl(SIDE)
                .pr(8.0)
                .center_y()
                .child(text(title).font(TITLE).color(p.ink).grow(1.0))
                .child(icon_button("close-panel", &CLOSE, "Close", p).on_press(State::close_panel)),
        )
        .child(body.key(format!("{key}-body")).w_full())
}

pub fn view(s: &State, panel: Panel, p: Paint, cx: &mut Cx<State>) -> El {
    let body = match (panel, &s.book) {
        (Panel::Contents, Some(book)) => contents(book, p),
        (Panel::Search, Some(_)) => search(s, p),
        (Panel::Notes, Some(book)) => highlights(book, p),
        (Panel::Text, _) => look::text_sheet(s, p),
        (Panel::Colours, _) => look::colours(s, p, inner(cx)),
        (Panel::Light, _) => look::light(s, p, inner(cx)),
        (Panel::Settings, _) => options::view(s, p),
        (_, None) => el(),
    };
    titled(panel, p, cx, body)
}

fn inner(cx: &mut Cx<State>) -> f32 {
    cx.window_size().0.min(WIDEST) - 2.0 * SIDE
}

fn list(
    count: usize,
    height: f32,
    key: impl for<'a> Fn(&'a State, usize) -> Cow<'a, str> + 'static,
    build: impl Fn(&State, usize) -> El + 'static,
) -> El {
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(
            col()
                .w_full()
                .growth(GrowthSpec::default())
                .virtual_rows(count, height, key, build),
        )
}

fn nothing(line: &str, p: Paint) -> El {
    text(line.to_owned())
        .key("nothing")
        .font(LABEL)
        .color(p.muted)
        .wrap()
        .w_full()
        .px(SIDE)
        .py(12.0)
}

fn contents(book: &Book, p: Paint) -> El {
    if book.about.contents.is_empty() {
        return col().child(nothing("This book has no table of contents.", p));
    }
    let here = book.heading_at(book.at);
    let row_at = move |s: &State, i: usize| {
        let Some(h) = s.book.as_ref().and_then(|b| b.about.contents.get(i)) else {
            return el();
        };
        let now = here == Some(i);
        row()
            .w_full()
            .min_h(48.0)
            .center_y()
            .pl(SIDE + f32::from(h.depth.min(4)) * 18.0)
            .pr(SIDE)
            .py(8.0)
            .fill(p.ink.alpha(if now { 0.08 } else { 0.0 }))
            .role("button")
            .a11y_selected(now)
            .child(
                text(h.title.clone())
                    .font(if now { TITLE } else { LABEL })
                    .color(p.ink)
                    .wrap()
                    .grow(1.0)
                    .shrink(),
            )
            .on_press(move |s: &mut State| s.go_to_heading(i))
    };
    let count = book.about.contents.len();
    col().child(list(
        count,
        48.0,
        |_, i| format!("heading-{i}").into(),
        row_at,
    ))
}

fn search(s: &State, p: Paint) -> El {
    let field = text_input(&s.search.query, LABEL)
        .key("search-field")
        .label("Search this book")
        .placeholder("Search this book", p.muted)
        .color(p.ink)
        .grow(1.0)
        .shrink()
        .h(48.0)
        .px(16.0)
        .py(14.0)
        .radius(24.0)
        .fill(p.ink.alpha(0.06))
        .on_edit(|s: &mut State| &mut s.search.query)
        .on_submit(|s: &mut State, tx: &mut Tx| {
            s.search();
            tx.blur();
        });
    let go = row()
        .key("search-go")
        .h(48.0)
        .px(16.0)
        .center()
        .role("button")
        .child(text("Find").font(TITLE).color(p.ink))
        .on_press(|s: &mut State, tx: &mut Tx| {
            s.search();
            tx.blur();
        });
    let bar = row().w_full().pl(SIDE).pr(8.0).child(field).child(go);
    let found = s.search.hits.len();
    let line = match (found, s.search.done.as_str()) {
        (_, "") => String::new(),
        (0, done) => format!("“{done}” isn’t in this book."),
        (1, _) => "1 result".to_owned(),
        (MOST, _) => format!("The first {MOST} results"),
        (n, _) => format!("{n} results"),
    };
    col()
        .gap(8.0)
        .child(bar)
        .child(
            text(line)
                .key("search-count")
                .font(CAPTION)
                .color(p.muted)
                .px(SIDE),
        )
        .child(list(
            found,
            76.0,
            |_, i| format!("hit-{i}").into(),
            move |s: &State, i| {
                s.search
                    .hits
                    .get(i)
                    .map_or(el(), |hit| result(s, hit, i, p))
            },
        ))
}

/// A search result in its sentence, under its chapter's name (N8).
fn result(s: &State, hit: &Hit, i: usize, p: Paint) -> El {
    let chapter = s.book.as_ref().map(|b| b.chapter_title(hit.at));
    let mark = hit.before.len()..hit.before.len() + hit.text.len();
    col()
        .w_full()
        .px(SIDE)
        .py(10.0)
        .gap(3.0)
        .role("button")
        .child(
            text(chapter.unwrap_or_default())
                .font(CAPTION)
                .color(p.muted)
                .w_full()
                .truncate(),
        )
        .child(
            text(format!("{}{}{}", hit.before, hit.text, hit.after))
                .font(LABEL)
                .color(p.ink)
                .text_highlights([rune::TextHighlight::new(mark, p.ink.alpha(0.18))])
                .wrap()
                .w_full(),
        )
        .on_press(move |s: &mut State, tx: &mut Tx| {
            tx.blur();
            s.go_to_hit(i);
        })
}

fn highlights(book: &Book, p: Paint) -> El {
    let count = book.about.highlights.len();
    let body = if count == 0 {
        nothing(
            "Press and hold a word, then drag, to highlight or write a note.",
            p,
        )
    } else {
        list(
            count,
            84.0,
            |_, i| format!("highlight-{i}").into(),
            move |s: &State, i| highlight(s, i, p).unwrap_or_else(el),
        )
    };
    let mut buttons = row().w_full().px(SIDE).gap(8.0);
    if count > 0 {
        for (key, label, what) in [
            (
                "export-markdown",
                "Save as text",
                Export::HighlightsMarkdown,
            ),
            ("export-json", "Save as JSON", Export::HighlightsJson),
        ] {
            buttons = buttons.child(
                action(key, label, p)
                    .on_press(move |s: &mut State, tx: &mut Tx| files::save(s, what, tx)),
            );
        }
    }
    buttons = buttons.child(
        action("import-highlights", "Import", p)
            .on_press(|_: &mut State, tx: &mut Tx| files::take(Import::Highlights, tx)),
    );
    let body = if count == 0 {
        col().w_full().grow(1.0).child(body)
    } else {
        body
    };
    col().gap(8.0).child(body).child(buttons)
}

fn highlight(s: &State, i: usize, p: Paint) -> Option<El> {
    let h = s.book.as_ref()?.about.highlights.get(i)?;
    let mut lines = col()
        .grow(1.0)
        .shrink()
        .gap(3.0)
        .child(
            text(h.chapter_title.clone())
                .font(CAPTION)
                .color(p.muted)
                .w_full()
                .truncate(),
        )
        .child(
            text(h.text.replace('\n', " "))
                .font(LABEL)
                .color(p.ink)
                .max_lines(4)
                .w_full(),
        );
    if !h.note.is_empty() {
        lines = lines.child(
            text(h.note.clone())
                .font(CAPTION)
                .color(p.muted)
                .wrap()
                .w_full(),
        );
    }
    let bar = el().w(4.0).radius(2.0).fill(color(h.marker.rgb()));
    Some(
        row()
            .w_full()
            .px(SIDE)
            .py(10.0)
            .gap(12.0)
            .items_stretch()
            .role("button")
            .child(bar)
            .child(lines)
            .on_press(move |s: &mut State| s.go_to_highlight(i)),
    )
}

impl State {
    /// Closes the sheet; the menu it came from is still under it.
    pub fn close_panel(&mut self) {
        // Custom colours are reached through the theme row, everything else from the menu too.
        self.panel = None;
        self.confirm_delete = false;
    }

    pub fn go_to_heading(&mut self, i: usize) {
        let spot = self.book.as_ref().and_then(|b| {
            let heading = b.about.contents.get(i)?;
            Some(b.spot_of(heading))
        });
        if let Some(spot) = spot {
            self.jump(spot);
        }
    }

    /// Searches the open book for what is typed.
    pub fn search(&mut self) {
        let Some(book) = &self.book else { return };
        let query = self.search.query.text.trim().to_owned();
        self.search.hits = book.find(&query);
        self.search.done = query;
    }

    pub fn go_to_hit(&mut self, i: usize) {
        let Some(hit) = self.search.hits.get(i).cloned() else {
            return;
        };
        self.jump(hit.at);
        self.found = Some((hit.at, hit.end));
    }
}
