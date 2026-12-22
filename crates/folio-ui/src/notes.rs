//! What opens over the page: the buttons for selected text (DoD H1), a highlight and its note,
//! footnotes (N7) and links out of the book.

use std::rc::Rc;

use folio_core::{Friction, Marker};
use folio_doc::Chapter;
use folio_layout::Settings;
use rune::{BackGestureEvent, Cx, El, ScrollSpec, Tx, col, el, row, text, text_input};

use crate::flow::Popup;
use crate::page::Canvas;
use crate::select::{NoteEdit, Selection};
use crate::sheets::{SIDE, frame};
use crate::state::State;
use crate::style::{CAPTION, color};
use crate::widgets::{LABEL, Paint, TITLE, action};
use crate::{Book, Spot};

fn marker(key: String, m: Marker, on: bool, p: Paint) -> El {
    row()
        .key(key)
        .size(48.0, 48.0)
        .center()
        .role("button")
        .label(format!("{} highlight", m.label()))
        .a11y_selected(on)
        .child(
            el().size(28.0, 28.0)
                .radius(14.0)
                .fill(color(m.rgb()))
                .border(if on { 3.0 } else { 1.0 }, p.ink.alpha(0.55)),
        )
}

/// Colours, a note, copying and looking up, on whichever half of the screen the finger isn't.
pub fn toolbar(selection: Selection, p: Paint, cx: &mut Cx<State>) -> El {
    let (width, height) = cx.window_size();
    let [top, _, bottom, _] = cx.safe_area();
    let w = (width - 24.0).min(400.0);
    let y = if selection.low {
        top + 16.0
    } else {
        height - bottom - 16.0 - 112.0
    };
    let mut colours = row().w_full().justify_around();
    for m in Marker::ALL {
        colours = colours.child(marker(format!("mark-{}", m.id()), m, false, p).on_press(
            move |s: &mut State| {
                s.highlight(m);
            },
        ));
    }
    let button = |key: &'static str, label: &str| {
        row()
            .key(key)
            .grow(1.0)
            .h(48.0)
            .center()
            .role("button")
            .child(text(label.to_owned()).font(LABEL).color(p.ink))
    };
    col()
        .key("selection")
        .absolute((width - w) / 2.0, y)
        .size(w, 112.0)
        .padding(8.0)
        .radius(20.0)
        .fill(p.sheet)
        .border(1.0, p.ink.alpha(0.16))
        .on_press(|_: &mut State| {})
        .child(colours)
        .child(
            row()
                .w_full()
                .child(button("mark-note", "Note").on_press(State::annotate))
                .child(
                    button("mark-copy", "Copy").on_press(|s: &mut State, tx: &mut Tx| {
                        tx.copy(s.selected_text());
                        s.selection = None;
                    }),
                )
                .child(button("mark-look-up", "Look up").on_press(State::look_up)),
        )
}

/// A highlight: its words, its note being written, and its colour.
pub fn editor(book: &Book, note: &NoteEdit, p: Paint, cx: &mut Cx<State>) -> Option<El> {
    let i = note.highlight;
    let h = book.about.highlights.get(i)?;
    let mut colours = row().w_full().justify_around();
    for m in Marker::ALL {
        colours = colours.child(
            marker(format!("recolour-{}", m.id()), m, h.marker == m, p)
                .on_press(move |s: &mut State| s.set_marker(i, m)),
        );
    }
    let field = text_input(&note.edit, LABEL)
        .key("note-field")
        .label("Note")
        .placeholder("Write a note", p.muted)
        .color(p.ink)
        .wrap()
        .w_full()
        .min_h(84.0)
        .padding(12.0)
        .radius(14.0)
        .fill(p.ink.alpha(0.06))
        .on_edit_opt(|s: &mut State| s.note.as_mut().map(|n| &mut n.edit));
    Some(
        frame("note", p, cx)
            .px(SIDE)
            .gap(12.0)
            .on_back_gesture(|s: &mut State, ev, _| {
                if ev == BackGestureEvent::Committed {
                    s.keep_note();
                }
                true
            })
            .child(
                text(h.text.replace('\n', " "))
                    .key("note-quote")
                    .font(LABEL)
                    .color(p.muted)
                    .max_lines(3)
                    .w_full(),
            )
            .child(colours)
            .child(field)
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .child(
                        action("note-delete", "Remove highlight", p)
                            .on_press(move |s: &mut State| s.delete_highlight(i)),
                    )
                    .child(action("note-done", "Done", p).on_press(State::keep_note)),
            ),
    )
}

pub fn popup(s: &State, book: &Book, popup: &Popup, p: Paint, cx: &mut Cx<State>) -> El {
    let sheet = frame("popup", p, cx)
        .gap(12.0)
        .on_back_gesture(|s: &mut State, ev, _| {
            if ev == BackGestureEvent::Committed {
                s.popup = None;
            }
            true
        });
    match popup {
        Popup::Outside(url) => outside(sheet.px(SIDE), url, p),
        Popup::Note { content, at } => footnote(sheet, s, book, content, *at, p, cx),
    }
}

/// A link that leaves the book. Folio never goes online itself; the browser would.
fn outside(sheet: El, url: &str, p: Paint) -> El {
    let to = url.to_owned();
    sheet
        .child(text("This link leaves the book").font(TITLE).color(p.ink))
        .child(
            text(url.to_owned())
                .key("link")
                .font(CAPTION)
                .color(p.muted)
                .max_lines(4)
                .w_full(),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(action("link-copy", "Copy", p).on_press({
                    let url = to.clone();
                    move |s: &mut State, tx: &mut Tx| {
                        tx.copy(url.clone());
                        s.popup = None;
                    }
                }))
                .child(action("link-open", "Open in browser", p).on_press(
                    move |s: &mut State, tx: &mut Tx| {
                        s.popup = None;
                        if tx.open_url(&to).is_err() {
                            s.open_error = Some("That link can’t be opened.".to_owned());
                        }
                    },
                )),
        )
}

/// N7: the note in the book's own type, over the page it belongs to.
fn footnote(
    sheet: El,
    s: &State,
    book: &Book,
    content: &Rc<Chapter>,
    at: Option<Spot>,
    p: Paint,
    cx: &mut Cx<State>,
) -> El {
    let (width, height) = cx.window_size();
    let Some(page) = book.last_settings() else {
        return sheet;
    };
    let mut settings = Settings {
        scroll: true,
        ..page
    };
    settings.geometry.width = width.min(crate::sheets::WIDEST);
    let layout = book.lay_out(content, &settings);
    let canvas = Canvas {
        s,
        book,
        measure: book.measure(content, &settings),
        paint: p,
        marks: Rc::default(),
    };
    let items = layout.pages.first().map_or(&[][..], |p| p.items.as_slice());
    let tall = items.iter().map(|i| i.y + i.height).fold(0.0, f32::max);
    let mut body = el().w_full().h(tall);
    for (i, item) in items.iter().enumerate() {
        if let Some(e) = canvas.item(&layout, item) {
            body = body.child(
                e.key(format!("note-item-{i}"))
                    .absolute(settings.side_margin() + item.x, item.y),
            );
        }
    }
    let mut buttons = row().w_full().px(SIDE).gap(8.0);
    if let Some(spot) = at {
        buttons = buttons.child(
            action("note-go", "Go to the note", p).on_press(move |s: &mut State| s.jump(spot)),
        );
    }
    sheet
        .child(
            col()
                .key("footnote")
                .w_full()
                .h(tall.min(height * 0.4))
                .scroll(ScrollSpec::default())
                .child(body),
        )
        .child(
            buttons
                .child(action("popup-close", "Close", p).on_press(|s: &mut State| s.popup = None)),
        )
}

impl State {
    /// Hands the selected words to the phone's dictionary, and counts it (R3).
    fn look_up(&mut self) {
        let words = self.selected_text();
        self.selection = None;
        if let Some(shelf) = &self.shelf {
            shelf.look_up(&words);
        }
        self.note_friction(Some(Friction::Lookup));
    }
}
