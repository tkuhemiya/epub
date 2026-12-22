//! The library: every book opened or added, with covers, sorting, search, collections and where
//! each stands (DoD L8). Rows are built only as they come on screen, so 1,000 books scroll
//! as well as ten.

use folio_core::{Sort, Status};
use rune::tok::TextStyle;
use rune::{
    Align, BackGestureEvent, Cx, El, GrowthSpec, ScrollSpec, SurfaceFit, TextEdit, Tx, col, el,
    row, text, text_input,
};

use crate::sheets::{self, SIDE, frame};
use crate::state::{Panel, State};
use crate::style::{BODY, CAPTION, HEADLINE, TABULAR, color};
use crate::widgets::{LABEL, MORE, Paint, TITLE, action, choice, group, icon_button};
use crate::{Import, LibraryBook, files};

const COVER: [f32; 2] = [54.0, 80.0];
/// Pixels a point to keep covers at: as sharp as any phone shows them.
const COVER_SCALE: f32 = 3.0;
const ROW: f32 = 104.0;

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let palette = s.look.theme.palette(cx.system_dark());
    let p = Paint::new(palette);
    let (width, height) = cx.window_size();
    let safe = cx.safe_area();
    let page = if s.library.is_empty() {
        empty(s, p, safe)
    } else {
        library(s, p, safe)
    };
    let mut root = el().w_full().h_full().fill(color(palette.page)).child(page);
    if s.panel.is_none() && s.browse.editing.is_none() {
        return root;
    }
    root = root
        .on_back_gesture(|s: &mut State, ev, _| {
            if ev == BackGestureEvent::Committed {
                s.close_shelf_sheets();
            }
            true
        })
        .child(
            el().key("menu-scrim")
                .absolute(0.0, 0.0)
                .size(width, height)
                .fill(color(palette.page).alpha(0.72))
                .on_press(State::close_shelf_sheets),
        );
    let editing = s.browse.editing.as_ref();
    if let Some(book) = editing.and_then(|id| s.library.iter().find(|b| b.id == *id)) {
        root.child(edit_sheet(s, book, p, cx))
    } else if let Some(panel) = s.panel {
        root.child(sheets::view(s, panel, p, cx))
    } else {
        root
    }
}

fn empty(s: &State, p: Paint, [top, right, bottom, left]: [f32; 4]) -> El {
    let hint = if s.opened.is_some() {
        "Opening your book…"
    } else {
        "No books yet"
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
        .child(text("Folio").key("title").font(HEADLINE).color(p.ink))
        .child(
            text(hint)
                .key("hint")
                .font(BODY)
                .color(p.muted)
                .wrap()
                .align(Align::Center)
                .w_full(),
        );
    if let Some(url) = &s.opened {
        page = page.child(opened(url, p).align(Align::Center));
    }
    if s.shelf.is_some() {
        page = page.child(ways(p).mt(18.0));
    }
    page
}

fn opened(url: &str, p: Paint) -> El {
    text(url.to_owned())
        .key("opened")
        .font(CAPTION)
        .color(p.muted)
        .wrap()
        .w_full()
}

/// What isn't a book: adding some, the activity chart, settings.
fn ways(p: Paint) -> El {
    row()
        .w_full()
        .gap(8.0)
        .child(
            action("add-books", "Add books", p)
                .on_press(|_: &mut State, tx: &mut Tx| files::take(Import::Books, tx)),
        )
        .child(action("home-activity", "Activity", p).on_press(State::open_activity))
        .child(
            action("home-settings", "Settings", p)
                .on_press(|s: &mut State| s.panel = Some(Panel::Settings)),
        )
}

fn library(s: &State, p: Paint, [top, right, bottom, left]: [f32; 4]) -> El {
    let shown = s.shown_books();
    let mut page = col()
        .key("home")
        .w_full()
        .h_full()
        .pt(top + 20.0)
        .pr(right + SIDE)
        .pl(left + SIDE)
        .gap(12.0)
        .child(text("Folio").key("title").font(HEADLINE).color(p.ink))
        .child(ways(p));
    if let Some(url) = &s.opened {
        page = page.child(opened(url, p));
    }
    page = page.child(search_field(s, p)).child(filters(s, p));
    let count = shown.len();
    if count == 0 {
        return page.child(
            text("No books match.")
                .key("nothing")
                .font(LABEL)
                .color(p.muted),
        );
    }
    let shown = std::rc::Rc::new(shown);
    let (keys, rows) = (std::rc::Rc::clone(&shown), shown);
    page.child(
        col()
            .key("library-list")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .child(
                col()
                    .w_full()
                    .pb(bottom + 20.0)
                    .growth(GrowthSpec::default())
                    .virtual_rows(
                        count,
                        ROW,
                        move |s: &State, i| {
                            let id = keys.get(i).and_then(|&b| s.library.get(b));
                            id.map_or("gone".into(), |b| format!("row-{}", b.id).into())
                        },
                        move |s: &State, i| {
                            let book = rows.get(i).and_then(|&b| s.library.get(b));
                            book.map_or(el(), |b| book_row(s, b, p))
                        },
                    )
                    .virtual_row_heights(|_: &State, _| ROW),
            ),
    )
}

fn search_field(s: &State, p: Paint) -> El {
    text_input(&s.browse.query, LABEL)
        .key("library-search")
        .label("Search your books")
        .placeholder("Search your books", p.muted)
        .color(p.ink)
        .w_full()
        .h(48.0)
        .px(16.0)
        .py(14.0)
        .radius(24.0)
        .fill(p.ink.alpha(0.06))
        .on_edit(|s: &mut State| &mut s.browse.query)
        .on_submit(|_: &mut State, tx: &mut Tx| tx.blur())
}

/// Sorting, then status, then collections, in one strip that scrolls sideways.
fn filters(s: &State, p: Paint) -> El {
    let b = &s.browse;
    let mut strip = row().gap(6.0).child(
        choice(
            "sort",
            &format!("Sort: {}", b.sort.label().to_lowercase()),
            false,
            p,
        )
        .on_press(|s: &mut State| {
            let all = Sort::ALL;
            let now = all.iter().position(|o| *o == s.browse.sort).unwrap_or(0);
            s.browse.sort = all[(now + 1) % all.len()];
        }),
    );
    for status in Status::ALL {
        let on = b.status == Some(status);
        strip = strip.child(
            choice(format!("status-{}", status.id()), status.label(), on, p)
                .on_press(move |s: &mut State| s.browse.status = (!on).then_some(status)),
        );
    }
    for name in s.collections() {
        let on = b.collection.as_ref() == Some(&name);
        strip = strip.child(
            choice(format!("collection-{name}"), &name, on, p)
                .on_press(move |s: &mut State| s.browse.collection = (!on).then(|| name.clone())),
        );
    }
    row()
        .key("filters")
        .w_full()
        .h(48.0)
        .scroll_x()
        .child(strip)
}

fn cover(s: &State, book: &LibraryBook, p: Paint) -> El {
    let [w, h] = COVER;
    let frame = el()
        .size(w, h)
        .radius(4.0)
        .clip_rounded(4.0)
        .fill(p.ink.alpha(0.08));
    let image = s.cover(&book.id).filter(|i| i.error().is_none());
    if let Some(image) = image {
        return frame.child(el().size(w, h).pixels(image.pixels()));
    }
    // No picture: the title's first letter, as a bookbinder would.
    let letter: String = book.title.chars().take(1).collect();
    row()
        .size(w, h)
        .center()
        .radius(4.0)
        .fill(p.ink.alpha(0.08))
        .child(
            text(letter)
                .font(TextStyle::new(24.0, 500.0))
                .color(p.muted),
        )
}

fn book_row(s: &State, book: &LibraryBook, p: Paint) -> El {
    let (open, edit) = (book.id.clone(), book.id.clone());
    let standing = match (book.status, book.percent) {
        (Status::Reading, percent) => format!("{percent}%"),
        (status, _) => status.label().to_owned(),
    };
    let fraction = f32::from(book.percent.min(100)) / 100.0;
    let details = col()
        .grow(1.0)
        .shrink()
        .gap(3.0)
        .child(
            text(book.title.clone())
                .font(TITLE)
                .color(p.ink)
                .max_lines(2)
                .w_full(),
        )
        .child(
            text(book.author.clone())
                .font(CAPTION)
                .color(p.muted)
                .w_full()
                .truncate(),
        )
        .child(text(standing).font(TABULAR).color(p.muted))
        .child(
            row()
                .w_full()
                .h(2.0)
                .mt(2.0)
                .radius(1.0)
                .fill(p.ink.alpha(0.1))
                .child(el().h(2.0).fill(p.ink.alpha(0.45)).grow(fraction))
                .child(el().h(2.0).grow(1.0 - fraction)),
        );
    row()
        .w_full()
        .h(ROW)
        .center_y()
        .child(
            row()
                .key(format!("book-{}", book.id))
                .grow(1.0)
                .shrink()
                .h(ROW)
                .gap(14.0)
                .center_y()
                .role("button")
                .child(cover(s, book, p))
                .child(details)
                .on_press(move |s: &mut State| s.open_library_book(&open)),
        )
        .child(
            icon_button(
                format!("edit-{}", book.id),
                &MORE,
                &format!("Sort {} into collections", book.title),
                p,
            )
            .on_press(move |s: &mut State| s.browse.editing = Some(edit.clone())),
        )
}

/// Where a book stands, and the collections it's in.
fn edit_sheet(s: &State, book: &LibraryBook, p: Paint, cx: &mut Cx<State>) -> El {
    let mut statuses = row().w_full().gap(8.0);
    for status in Status::ALL {
        let id = book.id.clone();
        statuses = statuses.child(
            choice(
                format!("set-{}", status.id()),
                status.label(),
                book.status == status,
                p,
            )
            .on_press(move |s: &mut State| s.set_status(&id, status)),
        );
    }
    let mut collections = row().w_full().flex_wrap().gap(8.0);
    for name in s.collections() {
        let on = book.collections.contains(&name);
        let id = book.id.clone();
        collections = collections.child(
            choice(format!("in-{name}"), &name, on, p)
                .on_press(move |s: &mut State| s.set_in_collection(&id, &name, !on)),
        );
    }
    let new = text_input(&s.browse.new_collection, LABEL)
        .key("new-collection")
        .label("New collection")
        .placeholder("New collection", p.muted)
        .color(p.ink)
        .grow(1.0)
        .shrink()
        .h(48.0)
        .px(16.0)
        .py(14.0)
        .radius(24.0)
        .fill(p.ink.alpha(0.06))
        .on_edit(|s: &mut State| &mut s.browse.new_collection)
        .on_submit(|s: &mut State, tx: &mut Tx| {
            s.add_collection();
            tx.blur();
        });
    let add = row()
        .key("add-collection")
        .h(48.0)
        .px(16.0)
        .center()
        .role("button")
        .child(text("Add").font(TITLE).color(p.ink))
        .on_press(|s: &mut State, tx: &mut Tx| {
            s.add_collection();
            tx.blur();
        });
    frame("edit-book", p, cx)
        .px(SIDE)
        .gap(14.0)
        .child(
            text(book.title.clone())
                .font(TITLE)
                .color(p.ink)
                .max_lines(2)
                .w_full(),
        )
        .child(group("Reading status", p).child(statuses))
        .child(
            group("Collections", p)
                .child(collections)
                .child(row().w_full().child(new).child(add)),
        )
}

impl State {
    fn close_shelf_sheets(&mut self) {
        self.close_sheets();
        self.browse.editing = None;
    }

    /// Indexes into the library of the books that match the search and filters, sorted (L8).
    #[must_use]
    pub fn shown_books(&self) -> Vec<usize> {
        let b = &self.browse;
        let query = b.query.text.trim().to_lowercase();
        let words: Vec<&str> = query.split_whitespace().collect();
        let matches = |book: &LibraryBook| {
            let text = format!("{} {}", book.title, book.author).to_lowercase();
            b.status.is_none_or(|s| s == book.status)
                && b.collection
                    .as_ref()
                    .is_none_or(|c| book.collections.contains(c))
                && words.iter().all(|w| text.contains(w))
        };
        let mut shown: Vec<usize> = self
            .library
            .iter()
            .enumerate()
            .filter(|(_, book)| matches(book))
            .map(|(i, _)| i)
            .collect();
        // The library comes most recent first, and sorting is stable, so ties keep that order.
        let of = |i: &usize| &self.library[*i];
        match b.sort {
            Sort::Recent => {}
            Sort::Title => shown.sort_by_cached_key(|i| title_key(&of(i).title)),
            Sort::Author => shown.sort_by_cached_key(|i| author_key(&of(i).author)),
            Sort::Progress => shown.sort_by_key(|i| std::cmp::Reverse(of(i).percent)),
        }
        shown
    }

    /// Every collection's name, in order.
    #[must_use]
    pub fn collections(&self) -> Vec<String> {
        let mut all: Vec<String> = self
            .library
            .iter()
            .flat_map(|b| b.collections.iter().cloned())
            .collect();
        all.sort_by_key(|c| c.to_lowercase());
        all.dedup();
        all
    }

    pub fn set_status(&mut self, id: &str, status: Status) {
        if let Some(book) = self.library.iter_mut().find(|b| b.id == id) {
            book.status = status;
            if let Some(shelf) = &self.shelf {
                shelf.save_status(id, status);
            }
        }
    }

    pub fn set_in_collection(&mut self, id: &str, name: &str, inside: bool) {
        let Some(book) = self.library.iter_mut().find(|b| b.id == id) else {
            return;
        };
        book.collections.retain(|c| c != name);
        if inside {
            book.collections.push(name.to_owned());
        }
        if let Some(shelf) = &self.shelf {
            shelf.save_collections(id, &book.collections);
        }
        let gone = |c: &String| !self.collections().contains(c);
        if self.browse.collection.as_ref().is_some_and(gone) {
            self.browse.collection = None;
        }
    }

    /// Puts the book being sorted into the collection typed.
    fn add_collection(&mut self) {
        let name = self.browse.new_collection.text.trim().to_owned();
        if let Some(id) = self.browse.editing.clone()
            && !name.is_empty()
        {
            self.set_in_collection(&id, &name, true);
            self.browse.new_collection = TextEdit::new("");
        }
    }

    /// A book's cover, scaled down once and kept. None while there is no picture.
    fn cover(&self, id: &str) -> Option<rune::image::Image> {
        if let Some(known) = self.covers.borrow().get(id) {
            return known.clone();
        }
        let cache = &self.images.as_ref()?.0;
        let bytes = self.shelf.as_ref()?.cover(id);
        let image = bytes.map(|b| cache.load_resized(b, COVER, COVER_SCALE, SurfaceFit::Fill));
        self.covers
            .borrow_mut()
            .insert(id.to_owned(), image.clone());
        image
    }
}

/// Titles sort without their article.
fn title_key(title: &str) -> String {
    let title = title.to_lowercase();
    for article in ["the ", "a ", "an "] {
        if let Some(rest) = title.strip_prefix(article) {
            return rest.to_owned();
        }
    }
    title
}

/// Authors sort by surname; a name already turned around is left alone.
fn author_key(author: &str) -> String {
    let author = author.to_lowercase();
    if author.contains(',') {
        return author;
    }
    let last = author.split_whitespace().next_back().unwrap_or_default();
    format!("{last} {author}")
}
