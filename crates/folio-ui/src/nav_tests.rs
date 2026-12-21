//! Getting around a book: links, notes, contents, search, the scrubber, scrolling, and back.

use folio_core::{Friction, Look};
use rune::BackGestureEvent;

use crate::flow::SCROLL;
use crate::kit::{at, drag, el, find_on_page, open_panel, press, reading, rest, tap, words};
use crate::{Panel, Popup};

// DoD N7: a marked note reference, and a plain link that reads like one, open over the page.
#[test]
fn both_kinds_of_note_open_in_a_popup() {
    let (mut rt, _) = reading();
    let start = at(&rt);
    let settings = rt.state.book.as_ref().unwrap().last_settings().unwrap();
    for (mark, says) in [
        ("note1", "An aside about words."),
        ("note[2]", "2. A plain note"),
    ] {
        let (x, y) = find_on_page(&rt, &mark[4..]);
        assert!(y < settings.geometry.height);
        tap(&mut rt, x, y);
        assert!(words(&rt, "note-item-0").starts_with(says), "{mark}");
        assert_eq!(at(&rt), start, "the page stays where it was");
        press(&mut rt, "popup-close");
        assert!(rt.state.popup.is_none());
    }
    assert_eq!(rt.state.jumps, []);
}

// DoD N6: follow five links and come back through all of them.
#[test]
fn every_jump_can_be_undone_in_order() {
    let (mut rt, desk) = reading();
    let mut places = Vec::new();
    for link in [
        "two.xhtml#middle",
        "one.xhtml",
        "notes.xhtml",
        "two.xhtml",
        "notes.xhtml#p3",
    ] {
        places.push(at(&rt));
        rt.update(move |s, _| s.follow(link, false, "onward"));
        rest(&mut rt);
        assert_ne!(Some(&at(&rt)), places.last(), "{link} went nowhere");
    }
    while let Some(place) = places.pop() {
        press(&mut rt, "jump-back");
        assert_eq!(at(&rt), place);
    }
    assert!(rt.find("jump-back").is_none());
    assert_eq!(desk.friction.borrow().len(), 5);
}

#[test]
fn a_link_in_the_text_jumps_and_a_web_link_asks_first() {
    let (mut rt, _) = reading();
    let (x, y) = find_on_page(&rt, "Onward to");
    tap(&mut rt, x, y);
    assert_eq!(at(&rt).chapter, 1);
    assert!(
        at(&rt).pos.block > 10,
        "lands on the element, not the chapter"
    );
    press(&mut rt, "jump-back");
    let (x, y) = find_on_page(&rt, "Away");
    tap(&mut rt, x, y);
    assert!(matches!(&rt.state.popup, Some(Popup::Outside(u)) if u.contains("example.org")));
}

// DoD L1, N6: the contents mark where you are, go where they say, and can be undone.
#[test]
fn the_contents_lead_to_their_headings() {
    let (mut rt, _) = reading();
    open_panel(&mut rt, "open-contents");
    assert!(el(&rt, "heading-0").rect[3] >= 48.0);
    press(&mut rt, "heading-2");
    assert_eq!(at(&rt).chapter, 1);
    assert!(rt.state.panel.is_none());
    tap(&mut rt, 206.0, 446.0);
    assert!(words(&rt, "menu-chapter").starts_with("The Middle"));
    press(&mut rt, "menu-back");
    assert_eq!(at(&rt).chapter, 0);
}

// DoD N8: results come in their sentences, and tapping one goes there and marks it.
#[test]
fn search_shows_results_in_context() {
    let (mut rt, _) = reading();
    open_panel(&mut rt, "open-search");
    rt.update(|s, _| s.search.query = rune::TextEdit::new("MIDDLE of it"));
    press(&mut rt, "search-go");
    assert_eq!(words(&rt, "search-count"), "1 result");
    let hit = &rt.state.search.hits[0];
    assert_eq!(
        (hit.before.as_str(), hit.text.as_str()),
        ("The ", "middle of it")
    );
    press(&mut rt, "hit-0");
    assert_eq!(at(&rt).chapter, 1);
    assert!(rt.state.found.is_some());
    assert!(rt.state.offers_way_back());
}

// DoD N8: a 1 MB book in under a second, parsing included. Debug builds get the slack they need.
#[test]
fn searching_a_megabyte_takes_under_a_second() {
    let body = crate::kit::paragraphs(700);
    let chapters: Vec<_> = (0..10)
        .map(|_| crate::kit::parse(&body, "c.xhtml"))
        .collect();
    let size: usize = chapters.iter().map(folio_doc::Chapter::char_count).sum();
    assert!(size > 1_000_000, "{size}");
    let book = crate::Book::new(
        "b".into(),
        "B".into(),
        chapters,
        std::collections::HashMap::new(),
    );
    let start = std::time::Instant::now();
    assert_eq!(book.find("nowhere to be found"), []);
    assert_eq!(book.find("gust of wind").len(), 300);
    let limit = if cfg!(debug_assertions) { 3.0 } else { 0.5 };
    let took = start.elapsed().as_secs_f32();
    assert!(took < limit, "{took} s");
}

// DoD N5: the scrubber has a mark for each chapter, and letting go jumps.
#[test]
fn the_scrubber_marks_chapters_and_jumps() {
    let (mut rt, _) = reading();
    tap(&mut rt, 206.0, 446.0);
    assert!(
        rt.find("scrubber-mark-1").is_some(),
        "two chapters after the first"
    );
    let [x, y, w, h] = el(&rt, "scrubber").rect;
    drag(&mut rt, (x + 12.0, y + h / 2.0), (x + w * 0.7, y + h / 2.0));
    assert_eq!(at(&rt).chapter, 1);
    assert!(rt.state.menu, "the menu stays for another try");
    assert_eq!(rt.state.jumps.len(), 1);
}

// DoD N5: the progress line can be hidden.
#[test]
fn the_progress_line_can_be_hidden() {
    let (mut rt, _) = reading();
    open_panel(&mut rt, "open-settings");
    press(&mut rt, "show-progress");
    assert!(rt.find("progress").is_none());
}

fn scrolling() -> (rune::Runtime<crate::State>, std::rc::Rc<crate::kit::Desk>) {
    let (mut rt, desk) = reading();
    rt.update(|s, _| s.restyle(|l| l.scroll = true));
    rest(&mut rt);
    (rt, desk)
}

// DoD N1: scrolling is a choice per book, keeps its place, and leads into the next chapter.
#[test]
fn a_book_can_be_read_in_one_scroll() {
    assert!(!Look::default().scroll, "a fresh install opens in pages");
    let (mut rt, desk) = scrolling();
    assert!(desk.look.borrow().is_some_and(|l| l.scroll));
    assert!(rt.find(SCROLL).is_some());
    let start = at(&rt);
    for _ in 0..10 {
        rt.wheel(206.0, 450.0, -200.0);
        rest(&mut rt);
    }
    let there = at(&rt);
    assert!(there > start, "scrolling moves the place");
    assert!(!desk.pages.borrow().is_empty(), "screens read are logged");
    // Turning the setting off and on again lands on the same words.
    rt.update(|s, _| s.restyle(|l| l.scroll = false));
    rest(&mut rt);
    assert_eq!(at(&rt), there);
    rt.update(|s, _| s.restyle(|l| l.scroll = true));
    rest(&mut rt);
    let settings = rt.state.book.as_ref().unwrap().last_settings().unwrap();
    let layout = rt
        .state
        .book
        .as_ref()
        .unwrap()
        .layout(0, &settings)
        .unwrap();
    let line = |spot: crate::Spot| layout.y_of(spot.pos).unwrap();
    assert!((line(at(&rt)) - line(there)).abs() < 1.0);
    for _ in 0..80 {
        rt.wheel(206.0, 450.0, -400.0);
        rt.frame(0.016);
    }
    rest(&mut rt);
    press(&mut rt, "scroll-next");
    assert_eq!(at(&rt).chapter, 1);
    assert!(rt.find("scroll-previous").is_some());
}

// DoD I2, N1: the volume keys turn pages, or scroll a screenful.
#[test]
fn volume_keys_turn_and_scroll() {
    let (mut rt, _) = reading();
    let start = at(&rt);
    rt.update(|s, tx| s.turn_by_key(true, tx));
    rest(&mut rt);
    assert!(at(&rt) > start);
    rt.update(|s, tx| s.turn_by_key(false, tx));
    rest(&mut rt);
    assert_eq!(at(&rt), start);
    let (mut rt, _) = scrolling();
    rt.update(|s, tx| s.turn_by_key(true, tx));
    rest(&mut rt);
    assert!(at(&rt) > start);
}

// DoD I1: the sides' order and width are yours. I3: the very edge never turns.
#[test]
fn tap_zones_mirror_widen_and_ignore_a_grip() {
    let (mut rt, _) = reading();
    let start = at(&rt);
    tap(&mut rt, 406.0, 600.0);
    assert_eq!(at(&rt), start, "a palm on the edge turns nothing");
    tap(&mut rt, 380.0, 600.0);
    let second = at(&rt);
    assert!(second > start);
    rt.update(|s, _| s.adjust(|p| p.controls.mirrored = true));
    rest(&mut rt);
    tap(&mut rt, 380.0, 600.0);
    assert_eq!(at(&rt), start, "back is on the right for the left hand");
    rt.update(|s, _| {
        s.adjust(|p| {
            p.controls.mirrored = false;
            p.controls.side_share = 0.4;
        });
    });
    rest(&mut rt);
    tap(&mut rt, 380.0, 600.0);
    tap(&mut rt, 150.0, 600.0);
    assert_eq!(at(&rt), start, "wider sides reach further");
}

// DoD I1, I3: the middle and the foot of the page, an upside-down T, never turn it, however the
// finger moves there.
#[test]
fn only_the_sides_of_the_page_turn_it() {
    let (mut rt, _) = reading();
    tap(&mut rt, 380.0, 600.0);
    let here = at(&rt);
    for (x, y) in [
        (206.0, 80.0),
        (206.0, 446.0),
        (140.0, 600.0),
        (272.0, 600.0),
        (30.0, 800.0),
        (206.0, 860.0),
        (380.0, 800.0),
    ] {
        tap(&mut rt, x, y);
        assert_eq!(at(&rt), here, "a tap at {x}, {y} turned the page");
        rt.state.close_sheets();
        rest(&mut rt);
    }
    // Leaving for the home screen, calling up the bar, pulling down the shade.
    for (from, to) in [
        ((206.0, 888.0), (206.0, 300.0)),
        ((300.0, 885.0), (300.0, 800.0)),
        ((380.0, 840.0), (120.0, 840.0)),
        ((206.0, 4.0), (206.0, 500.0)),
        ((12.0, 888.0), (12.0, 300.0)),
    ] {
        drag(&mut rt, from, to);
        assert_eq!(at(&rt), here, "a swipe from {from:?} turned the page");
        assert!(!rt.state.menu, "a swipe from {from:?} opened the menu");
        assert!(rt.state.prefs.light.brightness.is_none());
    }
    drag(&mut rt, (206.0, 700.0), (206.0, 300.0));
    assert!(at(&rt) > here, "a swipe on the page still turns it");
}

/// Lets time pass with no finger down, and then a little more to see what it did.
fn wait(rt: &mut rune::Runtime<crate::State>, ms: u64) {
    rt.advance_wall_time(std::time::Duration::from_millis(ms));
    rest(rt);
}

// DoD N5, Q1: a turn shows the page's number at once; it goes by itself and leaves the page still.
#[test]
fn the_page_number_comes_with_a_turn_and_goes_by_itself() {
    let (mut rt, _) = reading();
    assert!(rt.find("page-number").is_none(), "nothing has turned yet");
    rt.pointer_down(380.0, 600.0);
    rt.pointer_up(380.0, 600.0);
    rt.frame(0.016);
    let pages = {
        let book = rt.state.book.as_ref().unwrap();
        let settings = book.last_settings().unwrap();
        book.layout(0, &settings).unwrap().pages.len()
    };
    assert_eq!(
        words(&rt, "page-number-text"),
        format!("2 of {pages} in chapter")
    );
    let shown = el(&rt, "page-number").opacity;
    assert!(shown > 0.99, "it comes at {shown}");
    wait(&mut rt, 1_500);
    assert!(el(&rt, "page-number").opacity > 0.99, "it went too soon");
    wait(&mut rt, 600);
    rest(&mut rt);
    assert!(el(&rt, "page-number").opacity < 0.01, "it is still there");
    assert!(!rt.animating(), "the page isn't still");
    assert_eq!(rt.next_wake(), None, "something would draw again");
    tap(&mut rt, 380.0, 600.0);
    assert!(el(&rt, "page-number").opacity > 0.99, "it comes back");
}

// DoD R3: quick back-turns are counted.
#[test]
fn a_quick_turn_back_is_friction() {
    let (mut rt, desk) = reading();
    tap(&mut rt, 380.0, 600.0);
    tap(&mut rt, 60.0, 600.0);
    assert_eq!(*desk.friction.borrow(), [Friction::QuickBack]);
}

// DoD P5, P6: the menu says how long is left, and it never jumps up while reading on.
#[test]
fn time_left_falls_as_you_read() {
    let (mut rt, _) = reading();
    tap(&mut rt, 206.0, 446.0);
    assert!(words(&rt, "time-left").contains("left in chapter"));
    let (_, first) = rt.state.time_left().unwrap();
    tap(&mut rt, 206.0, 100.0);
    let mut last = first;
    for _ in 0..6 {
        tap(&mut rt, 380.0, 600.0);
        let (_, now) = rt.state.time_left().unwrap();
        assert!(now <= last * 1.1 + 1e-3, "{now} after {last}");
        last = now;
    }
    assert!(last < first);
}

// DoD I1, I5: back closes a sheet, then the menu, then leaves; and everything is in reach.
#[test]
fn back_steps_out_of_sheets_one_at_a_time() {
    let (mut rt, _) = reading();
    open_panel(&mut rt, "open-text");
    assert_eq!(rt.state.panel, Some(Panel::Text));
    assert!(rt.back_gesture(BackGestureEvent::Committed));
    rest(&mut rt);
    assert!(rt.state.panel.is_none() && rt.state.menu);
    for key in [
        "scrubber",
        "theme-system",
        "quick-warm",
        "open-contents",
        "open-settings",
    ] {
        let [_, y, _, h] = el(&rt, key).rect;
        assert!(
            y > crate::kit::S24_FE.1 * 0.45,
            "{key} is out of a thumb's reach"
        );
        assert!(h >= 48.0, "{key} is {h} dp tall");
    }
    assert!(rt.back_gesture(BackGestureEvent::Committed));
    rest(&mut rt);
    assert!(!rt.state.menu && rt.state.book.is_some());
}

// DoD N1, I1: a finger that scrolls hasn't tapped; one that stays put has.
#[test]
fn scrolling_with_a_finger_is_not_a_tap() {
    use rune::TouchPhase;

    let (mut rt, _) = scrolling();
    let start = at(&rt);
    let mut clock = 1.0;
    let mut stroke = |rt: &mut rune::Runtime<crate::State>, travel: f32| {
        rt.touch(1, TouchPhase::Started, 206.0, 600.0, clock);
        for step in 1..=12_u8 {
            clock += 0.016;
            let y = 600.0 - travel * f32::from(step) / 12.0;
            rt.touch(1, TouchPhase::Moved, 206.0, y, clock);
            rt.frame(0.016);
        }
        rt.touch(1, TouchPhase::Ended, 206.0, 600.0 - travel, clock);
        // Until the glide is over: a touch before that only stops it.
        for _ in 0..240 {
            rt.frame(0.016);
        }
        clock += 4.0;
    };
    stroke(&mut rt, 300.0);
    assert!(at(&rt) > start, "the finger didn't scroll");
    assert!(!rt.state.menu, "scrolling opened the menu");
    stroke(&mut rt, 0.0);
    assert!(rt.state.menu, "a tap should open the menu");
}
