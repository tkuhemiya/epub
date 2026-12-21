//! Highlights and notes.

use folio_core::{Face, Formatting, Friction, Marker, ThemeMode};
use rune::{Runtime, TextEdit};

use crate::State;
use crate::kit::{S24_FE, find_on_page, press, reading, rest, tap};

/// Presses and holds on a word, drags to another, and lets go.
fn hold(rt: &mut Runtime<State>, from: &str, to: &str) {
    let (x, y) = find_on_page(rt, from);
    let (x2, y2) = find_on_page(rt, to);
    rt.pointer_down(x, y);
    for _ in 0..60 {
        rt.frame(0.016);
    }
    rt.pointer_move(x2, y2);
    rt.frame(0.016);
    rt.pointer_up(x2, y2);
    rest(rt);
}

// DoD H1: one tap for a highlight after selecting, one more for a note.
#[test]
fn a_held_word_highlights_in_one_tap() {
    let (mut rt, desk) = reading();
    hold(&mut rt, "Words", "note1");
    assert_eq!(rt.state.selected_text(), "Words with a note1");
    press(&mut rt, "mark-green");
    let saved = desk.highlights.borrow().clone();
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].marker, Marker::Green);
    assert_eq!(saved[0].text, "Words with a note1");
    assert_eq!(saved[0].chapter_title, "One");
    assert!(rt.state.bare_page());
}

#[test]
fn a_note_is_written_and_kept() {
    let (mut rt, desk) = reading();
    hold(&mut rt, "marked", "marked");
    press(&mut rt, "mark-note");
    rt.update(|s, _| s.note.as_mut().unwrap().edit = TextEdit::new("Remember this."));
    press(&mut rt, "note-done");
    assert_eq!(desk.highlights.borrow()[0].note, "Remember this.");
    // Tapping the highlight opens it again, to change or remove.
    let (x, y) = find_on_page(&rt, "marked");
    tap(&mut rt, x, y);
    press(&mut rt, "note-delete");
    assert!(desk.highlights.borrow().is_empty());
}

// DoD N3: the keyboard makes the window shorter. The page under a note stays as it was.
#[test]
fn the_page_holds_still_under_the_keyboard() {
    let (mut rt, _) = reading();
    hold(&mut rt, "marked", "marked");
    press(&mut rt, "mark-note");
    let settings = |rt: &Runtime<State>| rt.state.book.as_ref().unwrap().last_settings();
    let before = settings(&rt);
    let shorter = (S24_FE.0, S24_FE.1 / 2.0);
    rt.set_viewport(shorter, 1.0);
    rest(&mut rt);
    assert_eq!(settings(&rt), before);
    // Without a keyboard to blame, a shorter window is a shorter page.
    press(&mut rt, "note-done");
    rest(&mut rt);
    assert_ne!(settings(&rt), before);
}

// DoD H2: highlights stay on the same words through every setting.
#[test]
fn highlights_stay_on_their_words() {
    let (mut rt, _) = reading();
    hold(&mut rt, "Words", "note1");
    press(&mut rt, "mark-yellow");
    let marked = |rt: &Runtime<State>| {
        let book = rt.state.book.as_ref().unwrap();
        let (_, start, end) = book.highlights_in(0)[0];
        book.text_between(0, start, end)
    };
    let changes: [fn(&mut State); 7] = [
        |s| s.set_face(Face::Atkinson),
        |s| s.set_type(|t| t.with_scale(2.0)),
        |s| s.set_type(|t| t.with_letter_spacing(0.2)),
        |s| s.set_theme(ThemeMode::Night),
        |s| s.set_type(|t| folio_core::Typography { bionic: true, ..t }),
        |s| s.set_formatting(Formatting::Plain),
        |s| s.restyle(|l| l.scroll = true),
    ];
    for change in changes {
        rt.update(move |s, _| change(s));
        rest(&mut rt);
        assert_eq!(marked(&rt), "Words with a note1");
    }
}

// DoD H1, N1: the word under the finger is the one marked, however far the page has scrolled.
#[test]
fn words_are_marked_where_they_have_scrolled_to() {
    let (mut rt, desk) = reading();
    rt.update(|s, _| s.restyle(|l| l.scroll = true));
    rest(&mut rt);
    let (_, before) = find_on_page(&rt, "marked");
    rt.wheel(206.0, 450.0, -60.0);
    rest(&mut rt);
    let (x, y) = find_on_page(&rt, "marked");
    assert!(y < before - 30.0, "the page didn't scroll");
    hold(&mut rt, "marked", "marked");
    press(&mut rt, "mark-green");
    assert_eq!(desk.highlights.borrow()[0].text, "marked");
    tap(&mut rt, x, y);
    press(&mut rt, "note-delete");
    assert!(desk.highlights.borrow().is_empty());
}

// DoD R3: looking a word up is counted.
#[test]
fn looking_up_a_word_is_counted() {
    let (mut rt, desk) = reading();
    hold(&mut rt, "marked", "marked");
    press(&mut rt, "mark-look-up");
    assert_eq!(*desk.looked_up.borrow(), ["marked"]);
    assert_eq!(*desk.friction.borrow(), [Friction::Lookup]);
}
