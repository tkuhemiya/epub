//! Moving through a book: taps and swipes (DoD I1), page turns, jumps and the way back (N6),
//! links and notes (N7), and continuous scroll (N1).

use std::rc::Rc;

use folio_core::pace::Smooth;
use folio_core::{Clock, Friction};
use folio_doc::{Block, BlockContent, BlockRole, Chapter, Position};
use folio_layout::{Layout, Settings};
use rune::Tx;

use crate::book::Spot;
use crate::place::words_between;
use crate::shelf::PageSeen;
use crate::state::State;
use crate::{Book, PageMove, Turn, turn};

/// Taps this close to an edge of the bare page never turn it: they're a palm or a grip (I3).
/// Android's side of the guard drops short and many-fingered touches before they get here.
const GRIP: f32 = 10.0;
/// The way back stays on the page for this many turns after a jump; the menu keeps it longer.
const BACK_STAYS: u32 = 6;
/// Room at the top of a scrolled chapter for the way to the one before.
pub const TURNSTILE: f32 = 72.0;
/// Continuous scroll keeps its place at most this often while moving, in milliseconds.
const SAVE_EVERY_MS: i64 = 700;
/// A note's number is far smaller than a fingertip, so a tap looks around the point too.
const NEAR: [(f32, f32); 9] = [
    (0.0, 0.0),
    (-7.0, 0.0),
    (7.0, 0.0),
    (0.0, 9.0),
    (0.0, -7.0),
    (-14.0, 0.0),
    (14.0, 0.0),
    (-10.0, 9.0),
    (10.0, 9.0),
];
/// The key of the scrolled chapter.
pub const SCROLL: &str = "scroll";

/// Something shown over the page without leaving it.
#[derive(Debug, Clone)]
pub enum Popup {
    /// A footnote (N7), and where it is in the book when it has a place of its own.
    Note {
        content: Rc<Chapter>,
        at: Option<Spot>,
    },
    /// A link out of the book, which only opens if the reader says so.
    Outside(String),
}

/// Where a tap landed on the page.
struct Hit {
    link: Option<(String, bool, String)>,
    pos: Position,
}

impl State {
    /// DoD I1: the back zone goes back, the centre opens the menu, the rest goes forward. Links
    /// and highlights under the finger come first.
    pub fn tap(&mut self, x: f32, y: f32) {
        self.open_error = None;
        if self.menu || self.panel.is_some() || self.popup.is_some() || self.note.is_some() {
            self.keep_note();
            self.close_sheets();
            return;
        }
        if self.selection.take().is_some() {
            return;
        }
        let Some(settings) = self.book.as_ref().and_then(Book::last_settings) else {
            return;
        };
        let (w, h) = (settings.geometry.width, settings.geometry.height);
        // The strip under the text, where the progress bar is, opens the menu.
        let strip = y > h - settings.geometry.inset_bottom;
        if !strip && let Some(hit) = self.hit(x, y, &settings) {
            if let Some((link, noteref, text)) = hit.link {
                self.follow(&link, noteref, &text);
                return;
            }
            if self.open_highlight_at(hit.pos) {
                return;
            }
        }
        let controls = self.prefs.controls;
        let centre = x > w * 0.3 && x < w * 0.7 && y > h * 0.3 && y < h * 0.7;
        if centre || strip || settings.scroll {
            self.menu = true;
            return;
        }
        if x < GRIP || x > w - GRIP {
            return;
        }
        // Mirrored for the left hand: back is on the right.
        let from_back = if controls.mirrored { w - x } else { x };
        let turn = if from_back < w * controls.back_share {
            Turn::Back
        } else {
            Turn::Forward
        };
        self.turn_page(PageMove {
            turn,
            vertical: false,
        });
    }

    /// DoD I1: a finished swipe turns the page; left or up goes forward, right or down back.
    /// Returns false when the drag was too short to be a swipe (it is a tap then).
    pub fn swipe(&mut self, dx: f32, dy: f32) -> bool {
        let Some(m) = turn::swipe(dx, dy) else {
            return false;
        };
        if self.menu {
            self.menu = false;
        } else if !self.look.scroll && self.bare_page() {
            self.turn_page(m);
        }
        true
    }

    /// A volume key (I2): turns the page, or scrolls a screenful in continuous scroll.
    pub fn turn_by_key(&mut self, forward: bool, tx: &mut Tx) {
        if self.book.is_none() || self.activity.is_some() {
            return;
        }
        self.close_sheets();
        if self.look.scroll {
            tx.scroll_page(SCROLL, if forward { 1 } else { -1 });
            return;
        }
        let turn = if forward { Turn::Forward } else { Turn::Back };
        self.turn_page(PageMove {
            turn,
            vertical: false,
        });
    }

    pub fn turn_page(&mut self, m: PageMove) {
        let Some(book) = &mut self.book else { return };
        self.last_move = m;
        let seen = book.words_on_page();
        let chapter = book.at.chapter;
        if !book.turn(m.turn) {
            return;
        }
        self.scroll.placed = false;
        self.found = None;
        if book.at.chapter != chapter {
            // A new chapter's time left starts over; the book's carries on.
            self.left.set((Smooth::default(), self.left.get().1));
        }
        self.since_jump = self.since_jump.saturating_add(1);
        self.save_place();
        self.page_seen(chapter, seen);
        let friction = self.turns.turned(m.turn == Turn::Forward, now_ms());
        self.note_friction(friction);
    }

    pub(crate) fn note_friction(&self, what: Option<Friction>) {
        if let (Some(what), Some(shelf), Some(book)) = (what, &self.shelf, &self.book) {
            shelf.friction(&book.id, what);
        }
    }

    /// Logs the page just left, with every setting it was read in (R1, R2).
    fn page_seen(&self, chapter: usize, words: u32) {
        let (Some(book), Some(store)) = (&self.book, &self.shelf) else {
            return;
        };
        let clock = crate::state::clock(now_ms());
        store.page_read(&PageSeen {
            book: book.id.clone(),
            title: book.title.clone(),
            chapter,
            words,
            settings: self.settings_now(clock),
        });
        // The pace may have moved; ask again when it is next shown.
        self.pace.set(None);
    }

    /// Every reading setting in effect, by name (R2).
    pub fn settings_now(&self, clock: Clock) -> Vec<(&'static str, String)> {
        let mut settings = self.look.pairs();
        let light = &self.prefs.light;
        let brightness = light
            .brightness
            .map_or("phone".to_owned(), |b| format!("{b:.2}"));
        settings.extend([
            ("warmth", format!("{:.2}", light.warmth_now(clock))),
            ("brightness", brightness),
            (
                "bedtime",
                if light.bedtime { "yes" } else { "no" }.to_owned(),
            ),
        ]);
        settings
    }

    pub fn save_place(&self) {
        if let (Some(book), Some(shelf)) = (&self.book, &self.shelf) {
            shelf.save_spot(&book.id, book.at);
            shelf.save_progress(&book.id, book.progress_percent());
        }
    }

    /// Goes to a place, remembering this one (N6).
    pub fn jump(&mut self, to: Spot) {
        let Some(book) = &self.book else { return };
        self.jumps.push(book.at);
        self.since_jump = 0;
        self.go(to);
    }

    /// Returns to the place before the last jump (N6).
    pub fn jump_back(&mut self) {
        if let Some(from) = self.jumps.pop() {
            self.since_jump = 0;
            self.go(from);
            self.note_friction(Some(Friction::Undo));
        }
    }

    fn go(&mut self, to: Spot) {
        let Some(book) = &mut self.book else { return };
        let forward = to > book.at;
        book.at = Spot {
            chapter: to.chapter.min(book.chapter_count().saturating_sub(1)),
            pos: to.pos,
        };
        self.last_move = PageMove {
            turn: if forward { Turn::Forward } else { Turn::Back },
            vertical: false,
        };
        // Reading time starts again here: the pages between weren't read.
        if let Some(shelf) = &self.shelf {
            shelf.book_opened(&book.id);
        }
        self.scroll.placed = false;
        self.scroll.mark = None;
        self.found = None;
        self.left.take();
        self.close_sheets();
        self.save_place();
    }

    /// Whether the way back shows on the page itself.
    pub fn offers_way_back(&self) -> bool {
        !self.jumps.is_empty() && self.since_jump < BACK_STAYS
    }

    /// Follows a link in the text: a note opens over the page, anything else is a jump.
    pub fn follow(&mut self, link: &str, noteref: bool, text: &str) {
        if link.contains("://") || link.starts_with("mailto:") {
            self.popup = Some(Popup::Outside(link.to_owned()));
            return;
        }
        let Some(book) = &self.book else { return };
        let Some((chapter, content, id)) = book.link_target(link) else {
            self.open_error = Some("That link leads nowhere in this book.".to_owned());
            return;
        };
        let pos = id.as_ref().and_then(|id| content.anchors.get(id)).copied();
        if (noteref || looks_like_a_note(text))
            && let Some(note) = id.as_ref().and_then(|id| note(&content, id))
        {
            self.popup = Some(Popup::Note {
                content: Rc::new(note),
                at: pos
                    .filter(|p| content.blocks.len() > p.block)
                    .map(|pos| Spot { chapter, pos }),
            });
            return;
        }
        self.jump(Spot {
            chapter,
            pos: pos.unwrap_or_default(),
        });
    }

    /// Where a window point falls in the column of the page or scrolled chapter.
    pub(crate) fn column_point(&self, x: f32, y: f32, settings: &Settings) -> (f32, f32) {
        let x = x - settings.side_margin();
        if settings.scroll {
            (x, y + self.scroll.y - self.scroll_lead(settings))
        } else {
            (x, y - settings.geometry.inset_top)
        }
    }

    /// Height above the first line of a scrolled chapter.
    pub(crate) fn scroll_lead(&self, settings: &Settings) -> f32 {
        let first = self.book.as_ref().is_none_or(|b| b.at.chapter == 0);
        settings.geometry.inset_top + if first { 0.0 } else { TURNSTILE }
    }

    fn hit(&self, x: f32, y: f32, settings: &Settings) -> Option<Hit> {
        let book = self.book.as_ref()?;
        let (x, y) = self.column_point(x, y, settings);
        let mut first = None;
        for (dx, dy) in NEAR {
            let Some(at) = book.text_at(settings, x + dx, y + dy) else {
                continue;
            };
            let link = book.link_at(at);
            if link.is_some() {
                return Some(Hit { link, pos: at });
            }
            if dx == 0.0 && dy == 0.0 {
                let hit = Some(Hit { link, pos: at });
                // A highlight right under the finger beats a link beside it.
                if book.highlight_at(at).is_some() {
                    return hit;
                }
                first = hit;
            }
        }
        first
    }

    /// Continuous scroll moved, or has just been laid out (N1).
    pub fn scrolled(&mut self, y: f32, tx: &mut Tx) {
        let Some((settings, layout)) = self.scroll_layout() else {
            return;
        };
        let lead = self.scroll_lead(&settings);
        let screen = settings.screen_height();
        let Some(book) = &mut self.book else { return };
        if !self.scroll.placed {
            self.scroll.placed = true;
            let start = book.at.pos == Position::default();
            let goal = if start {
                0.0
            } else {
                let line = layout.y_of(book.at.pos).unwrap_or(0.0);
                (line + lead - settings.geometry.inset_top).max(0.0)
            };
            self.scroll.y = goal;
            if (goal - y).abs() > 0.5 {
                tx.scroll_to_instant(SCROLL, 0.0, goal);
            }
            tx.live_only();
            return;
        }
        if (self.scroll.y - y).abs() < 0.01 {
            tx.live_only();
            return;
        }
        self.scroll.y = y;
        book.at.pos = layout.position_at(0, y - lead + settings.geometry.inset_top);
        let (at, progress) = (book.at, book.progress());
        self.screenful_seen(&layout, at, screen);
        if self.scroll_save_due() {
            self.save_place();
        }
        // The page itself moves without a rebuild; only the progress line needs one.
        if (progress - self.scroll.drawn_progress).abs() < 0.004 {
            tx.live_only();
        } else {
            self.scroll.drawn_progress = progress;
        }
    }

    fn scroll_save_due(&mut self) -> bool {
        let now = now_ms();
        let due = now - self.scroll.saved_ms >= SAVE_EVERY_MS;
        if due {
            self.scroll.saved_ms = now;
        }
        due
    }

    /// Logs a screenful once the reader has scrolled past it (R1).
    fn screenful_seen(&mut self, layout: &Layout, at: Spot, screen: f32) {
        let Some(mark) = self.scroll.mark.filter(|m| m.chapter == at.chapter) else {
            self.scroll.mark = Some(at);
            return;
        };
        let top = |spot: Spot| layout.y_of(spot.pos).unwrap_or(0.0);
        let moved = top(at) - top(mark);
        if moved < 0.0 {
            self.scroll.mark = Some(at);
            return;
        }
        if moved < screen * 0.9 {
            return;
        }
        self.scroll.mark = Some(at);
        let words = self
            .book
            .as_ref()
            .and_then(|b| b.chapter(at.chapter))
            .map_or(0, |c| words_between(&c, mark.pos, Some(at.pos)));
        self.page_seen(at.chapter, u32::try_from(words).unwrap_or(u32::MAX));
    }

    pub(crate) fn scroll_layout(&self) -> Option<(Settings, Rc<Layout>)> {
        let book = self.book.as_ref()?;
        let settings = book.last_settings().filter(|s| s.scroll)?;
        Some((settings, book.layout(book.at.chapter, &settings)?))
    }

    /// The next or previous chapter, from the ends of a scrolled one. Finishing a chapter this
    /// way counts the last screenful as read.
    pub fn next_chapter(&mut self, forward: bool) {
        let Some(book) = &self.book else { return };
        let at = book.at;
        let chapter = if forward {
            at.chapter + 1
        } else {
            at.chapter.saturating_sub(1)
        };
        if chapter >= book.chapter_count() || chapter == at.chapter {
            return;
        }
        if forward && let Some(content) = book.chapter(at.chapter) {
            let from = self.scroll.mark.unwrap_or(at).pos;
            let words = words_between(&content, from, None);
            self.page_seen(at.chapter, u32::try_from(words).unwrap_or(u32::MAX));
        }
        if let Some(book) = &mut self.book {
            book.at = Spot {
                chapter,
                pos: Position::default(),
            };
        }
        self.found = None;
        self.left.set((Smooth::default(), self.left.get().1));
        self.scroll.placed = false;
        self.scroll.mark = None;
        self.scroll.y = 0.0;
        self.save_place();
    }
}

/// Unix milliseconds.
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_millis()).ok())
        .unwrap_or(0)
}

/// Whether a link reads as a note's mark: a number or a symbol, bracketed or not (N7).
fn looks_like_a_note(text: &str) -> bool {
    let mark = text.trim().trim_matches(['[', ']', '(', ')', '.']);
    let short = (1..=4).contains(&mark.chars().count());
    let symbol = |c: char| matches!(c, '*' | '†' | '‡' | '§' | '¶' | '‖');
    let digit = |c: char| c.is_ascii_digit() || "⁰¹²³⁴⁵⁶⁷⁸⁹".contains(c);
    short && (mark.chars().all(digit) || mark.chars().all(symbol))
}

/// The blocks of note `id`: kept aside by the parser, or the paragraph it points at and those
/// after it, up to the next note.
fn note(chapter: &Chapter, id: &str) -> Option<Chapter> {
    const LONGEST: usize = 6;
    let blocks: Vec<Block> = if let Some(aside) = chapter.notes.get(id) {
        aside.clone()
    } else {
        let start = chapter.anchors.get(id)?.block;
        let begins_another = |i: usize| chapter.anchors.values().any(|p| p.block == i);
        let is_text = |b: &Block| {
            matches!(b.content, BlockContent::Text { .. })
                && !matches!(b.style.role, BlockRole::Heading(_))
        };
        chapter
            .blocks
            .iter()
            .enumerate()
            .skip(start)
            .take(LONGEST)
            .take_while(|(i, b)| *i == start || (is_text(b) && !begins_another(*i)))
            .map(|(_, b)| b.clone())
            .collect()
    };
    (!blocks.is_empty()).then(|| Chapter {
        blocks,
        families: chapter.families.clone(),
        fonts: chapter.fonts.clone(),
        ..Chapter::default()
    })
}

#[cfg(test)]
mod tests {
    use super::looks_like_a_note;

    // DoD N7
    #[test]
    fn numbers_and_daggers_are_note_marks_and_words_are_not() {
        for mark in ["1", "[12]", "(3)", "*", "††", "²"] {
            assert!(looks_like_a_note(mark), "{mark}");
        }
        for text in ["", "Chapter 4", "here", "a1", "12345"] {
            assert!(!looks_like_a_note(text), "{text}");
        }
    }
}
