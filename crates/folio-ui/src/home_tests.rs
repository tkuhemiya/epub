//! The library: finding, sorting and grouping books (DoD L8).

use std::rc::Rc;

use folio_core::{Sort, Status};
use rune::{Runtime, TextEdit};

use crate::kit::{Desk, el, press, rest, runtime};
use crate::{LibraryBook, State};

fn shelf_of(books: Vec<LibraryBook>) -> (Runtime<State>, Rc<Desk>) {
    let desk = Rc::new(Desk::default());
    *desk.books.borrow_mut() = books;
    let mut state = State {
        shelf: Some(desk.clone()),
        ..State::default()
    };
    state.refresh_library();
    (runtime(state), desk)
}

fn entry(id: &str, title: &str, author: &str, percent: u8) -> LibraryBook {
    LibraryBook {
        id: id.into(),
        title: title.into(),
        author: author.into(),
        percent,
        status: Status::from_percent(percent),
        ..LibraryBook::default()
    }
}

fn few() -> Vec<LibraryBook> {
    vec![
        entry("emma", "Emma", "Jane Austen", 100),
        entry("moon", "The Moonstone", "Wilkie Collins", 40),
        entry("alice", "Alice in Wonderland", "Lewis Carroll", 0),
    ]
}

fn shown(rt: &Runtime<State>) -> Vec<String> {
    let s = &rt.state;
    s.shown_books()
        .into_iter()
        .map(|i| s.library[i].id.clone())
        .collect()
}

#[test]
fn books_sort_and_filter() {
    let (mut rt, _) = shelf_of(few());
    assert_eq!(shown(&rt), ["emma", "moon", "alice"]);
    press(&mut rt, "sort");
    assert_eq!(rt.state.browse.sort, Sort::Title);
    assert_eq!(
        shown(&rt),
        ["alice", "emma", "moon"],
        "articles don't count"
    );
    press(&mut rt, "sort");
    assert_eq!(shown(&rt), ["emma", "alice", "moon"], "by surname");
    press(&mut rt, "status-reading");
    assert_eq!(shown(&rt), ["moon"]);
    press(&mut rt, "status-reading");
    rt.update(|s, _| s.browse.query = TextEdit::new("carroll al"));
    rest(&mut rt);
    assert_eq!(shown(&rt), ["alice"]);
    assert!(rt.find("book-emma").is_none());
}

#[test]
fn a_book_joins_a_collection_and_changes_status() {
    let (mut rt, desk) = shelf_of(few());
    press(&mut rt, "edit-emma");
    press(&mut rt, "set-to-read");
    rt.update(|s, _| s.browse.new_collection = TextEdit::new("Favourites"));
    press(&mut rt, "add-collection");
    press(&mut rt, "menu-scrim");
    let saved = desk.books.borrow()[0].clone();
    assert_eq!(saved.status, Status::ToRead);
    assert_eq!(saved.collections, ["Favourites"]);
    press(&mut rt, "collection-Favourites");
    assert_eq!(shown(&rt), ["emma"]);
}

// DoD L8: 1,000 books build only the rows on screen, and search answers within 200 ms.
#[test]
fn a_thousand_books_stay_quick() {
    let books = (0..1000)
        .map(|i| {
            entry(
                &format!("b{i}"),
                &format!("Book {i} of many"),
                "Some Author",
                10,
            )
        })
        .collect();
    let (mut rt, _) = shelf_of(books);
    let rows = |rt: &Runtime<State>| {
        let keyed = |k: &str| k.starts_with("book-");
        let all = rt.elements();
        all.iter()
            .filter(|e| e.key.as_deref().is_some_and(keyed))
            .count()
    };
    assert!((4..40).contains(&rows(&rt)), "{} rows built", rows(&rt));
    for _ in 0..20 {
        rt.wheel(206.0, 600.0, -900.0);
        rt.frame(0.016);
    }
    rest(&mut rt);
    assert!(rt.find("book-b0").is_none(), "it scrolled");
    assert!((4..40).contains(&rows(&rt)));
    let start = std::time::Instant::now();
    rt.update(|s, _| s.browse.query = TextEdit::new("book 777"));
    rt.frame(0.016);
    let took = start.elapsed().as_millis();
    assert!(took < 200, "{took} ms");
    assert_eq!(shown(&rt), ["b777"]);
    assert!(el(&rt, "book-b777").rect[3] >= 48.0);
}
