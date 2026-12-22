//! What the UI tests share: a book, a shelf that remembers what it is told, and fingers.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use folio_core::{Friction, Highlight, Look, Settings, Status};
use folio_doc::{Chapter, Styling, parse_chapter};
use rune::{ElementInfo, Env, Runtime};

use crate::{Book, Heading, LibraryBook, PageSeen, Shelf, Spot, State, view};

pub const S24_FE: (f32, f32) = (412.0, 892.0);

pub fn parse(body: &str, path: &str) -> Chapter {
    let xhtml = format!(
        r#"<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><body>{body}</body></html>"#
    );
    parse_chapter(&xhtml, path, Styling::Publisher, &mut |_| None).unwrap()
}

pub fn paragraphs(n: usize) -> String {
    let words = "It was a dark and stormy night; the rain fell in torrents, except at occasional intervals, when it was checked by a violent gust of wind.";
    let all: Vec<String> = (0..n)
        .map(|i| format!("<p>Paragraph {i}. {words}</p>"))
        .collect();
    all.concat()
}

/// Three chapters: notes and links in the first, plain text after.
pub fn book() -> Book {
    let one = format!(
        r##"<h2>One</h2>
        <p>Words with a note<a epub:type="noteref" href="#n1">1</a> marked up.</p>
        <p>Words with a plain note<a href="notes.xhtml#p2">[2]</a> linked.</p>
        <p><a href="two.xhtml#middle">Onward to the middle</a></p>
        <p><a href="https://example.org/">Away</a></p>
        {}<aside epub:type="footnote" id="n1"><p>An aside about words.</p></aside>"##,
        paragraphs(20)
    );
    let two = format!(
        r#"<h2>Two</h2>{}<p id="middle">The middle of it all.</p>{}"#,
        paragraphs(15),
        paragraphs(15)
    );
    let notes = r#"<h2>Notes</h2><p id="p1">First note.</p><p id="p2">2. A plain note, told at length.</p><p id="p3">Third.</p>"#;
    let paths = ["one.xhtml", "two.xhtml", "notes.xhtml"];
    let chapters = [one.as_str(), two.as_str(), notes]
        .iter()
        .zip(paths)
        .map(|(body, path)| parse(body, path))
        .collect();
    let mut book = Book::new("kit".into(), "A Kit".into(), chapters, HashMap::new());
    let heading = |title: &str, chapter, fragment: Option<&str>, depth| Heading {
        title: title.into(),
        depth,
        chapter,
        fragment: fragment.map(str::to_owned),
    };
    book.about.contents = vec![
        heading("One", 0, None, 0),
        heading("Two", 1, None, 0),
        heading("The Middle", 1, Some("middle"), 1),
        heading("Notes", 2, None, 0),
    ];
    book.about.paths = paths.map(str::to_owned).to_vec();
    book
}

/// Remembers everything the UI saves.
#[derive(Debug, Default)]
pub struct Desk {
    pub spots: RefCell<Vec<Spot>>,
    pub look: RefCell<Option<Look>>,
    pub settings: RefCell<Option<Settings>>,
    pub highlights: RefCell<Vec<Highlight>>,
    pub pages: RefCell<Vec<PageSeen>>,
    pub friction: RefCell<Vec<Friction>>,
    pub books: RefCell<Vec<LibraryBook>>,
    pub looked_up: RefCell<Vec<String>>,
}

impl Shelf for Desk {
    fn save_spot(&self, _: &str, spot: Spot) {
        self.spots.borrow_mut().push(spot);
    }
    fn page_read(&self, page: &PageSeen) {
        self.pages.borrow_mut().push(page.clone());
    }
    fn friction(&self, _: &str, what: Friction) {
        self.friction.borrow_mut().push(what);
    }
    fn save_settings(&self, settings: &Settings) {
        *self.settings.borrow_mut() = Some(*settings);
    }
    fn save_look(&self, _: &str, look: Option<&Look>) {
        *self.look.borrow_mut() = look.copied();
    }
    fn save_highlights(&self, _: &str, highlights: &[Highlight]) {
        *self.highlights.borrow_mut() = highlights.to_vec();
    }
    fn library_books(&self) -> Vec<LibraryBook> {
        self.books.borrow().clone()
    }
    fn save_status(&self, id: &str, status: Status) {
        for b in self.books.borrow_mut().iter_mut().filter(|b| b.id == id) {
            b.status = status;
        }
    }
    fn save_collections(&self, id: &str, collections: &[String]) {
        for b in self.books.borrow_mut().iter_mut().filter(|b| b.id == id) {
            b.collections = collections.to_vec();
        }
    }
    fn time_zone(&self) -> Option<String> {
        Some("Europe/London".into())
    }
    fn look_up(&self, word: &str) {
        self.looked_up.borrow_mut().push(word.into());
    }
}

pub fn runtime(state: State) -> Runtime<State> {
    let env = Env {
        system_dark: false,
        scale: 2.625,
    };
    let mut rt = Runtime::new(state, view, S24_FE, env);
    rt.frame(0.0);
    rt
}

/// The kit's book, open, with a shelf behind it.
pub fn reading() -> (Runtime<State>, Rc<Desk>) {
    let desk = Rc::new(Desk::default());
    let mut state = State {
        shelf: Some(desk.clone()),
        ..State::default()
    };
    state.show_book(book());
    (runtime(state), desk)
}

/// Lets everything in flight land.
pub fn rest(rt: &mut Runtime<State>) {
    for _ in 0..12 {
        rt.frame(0.05);
    }
}

pub fn tap(rt: &mut Runtime<State>, x: f32, y: f32) {
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rest(rt);
}

/// Scrolls `key` into view if its sheet has to, and taps it.
pub fn press(rt: &mut Runtime<State>, key: &str) {
    let to = key.to_owned();
    rt.update(move |_, tx| tx.scroll_into_view(to));
    rest(rt);
    rt.click(key);
    rest(rt);
}

pub fn open_panel(rt: &mut Runtime<State>, key: &str) {
    tap(rt, S24_FE.0 / 2.0, S24_FE.1 / 2.0);
    press(rt, key);
}

pub fn drag(rt: &mut Runtime<State>, from: (f32, f32), to: (f32, f32)) {
    rt.pointer_down(from.0, from.1);
    for i in 1..=8u8 {
        let t = f32::from(i) / 8.0;
        rt.pointer_move(from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
        rt.frame(0.008);
    }
    rt.pointer_up(to.0, to.1);
    rest(rt);
}

pub fn el(rt: &Runtime<State>, key: &str) -> ElementInfo {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("no {key}"))
}

pub fn words(rt: &Runtime<State>, key: &str) -> String {
    el(rt, key).text.unwrap_or_default()
}

pub fn at(rt: &Runtime<State>) -> Spot {
    rt.state.book.as_ref().unwrap().at
}

/// The middle of the first match for `needle` on the page, in window points.
pub fn find_on_page(rt: &Runtime<State>, needle: &str) -> (f32, f32) {
    let book = rt.state.book.as_ref().unwrap();
    let settings = book.last_settings().unwrap();
    let content = book.chapter(book.at.chapter).unwrap();
    let (block, byte) = content
        .blocks
        .iter()
        .enumerate()
        .find_map(|(i, b)| Some((i, b.text()?.find(needle)?)))
        .unwrap();
    let hits = |x: f32, y: f32| {
        let (cx, cy) = rt.state.column_point(x, y, &settings);
        book.text_at(&settings, cx, cy)
            .is_some_and(|p| p.block == block && (byte..byte + needle.len()).contains(&p.byte))
    };
    // No line is under 8 points tall and no word looked for under 6 wide.
    let first = (0u16..892)
        .step_by(8)
        .flat_map(|y| (0u16..412).step_by(6).map(move |x| (x, y)))
        .map(|(x, y)| (f32::from(x), f32::from(y)))
        .find(|&(x, y)| hits(x, y));
    let Some((x, y)) = first else {
        panic!("“{needle}” is not on the page");
    };
    // Out from there to the edges of the word, along its line and then across it.
    let reach = |step: (f32, f32)| {
        (1u8..=255)
            .map(f32::from)
            .take_while(|n| hits(x + n * step.0, y + n * step.1))
            .last()
            .unwrap_or(0.0)
    };
    let along = reach((1.0, 0.0)) - reach((-1.0, 0.0));
    let across = (reach((0.0, 1.0)) - reach((0.0, -1.0))).clamp(-16.0, 16.0);
    (x + along / 2.0, y + across / 2.0)
}
