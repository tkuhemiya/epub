//! Desktop reader E2E through `open_path`, `Library`, and `rune::Runtime` (DoD N1, N4, I1).
//! The checked-in fixture keeps this inside `cargo xtask ci` without the corpus.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::{LibraryShelf, open_path};
use folio_core::ThemeMode;
use folio_doc::{BlockContent, Chapter, Position};
use folio_layout::{Layout, Settings};
use folio_library::Library;
use folio_ui::{Book, Spot, State, view};
use rune::{ElementInfo, Env, Runtime};

/// Galaxy S24 FE logical size (dp), same as `folio::S24_FE` and `AGENTS.md`.
const S24_FE: (f32, f32) = (412.0, 892.0);
/// Device scale on the S24 FE; matches headless snapshots in docs and Android E2E coords.
const S24_SCALE: f32 = 2.625;

/// Forward tap: right 70% of width, below the centre menu box (I1 / `reader_tests`).
const TAP_FORWARD: (f32, f32) = (380.0, 800.0);
const TAP_BACK: (f32, f32) = (30.0, 400.0);
const TAP_MENU: (f32, f32) = (206.0, 446.0);

fn fixture_epub() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/e2e-reader.epub")
}

fn temp_library() -> (tempfile::TempDir, Library) {
    let dir = tempfile::tempdir().expect("tempdir");
    let lib = Library::new(dir.path().join("library"));
    (dir, lib)
}

fn open_book(path: &Path, lib: &Library) -> State {
    let mut s = State {
        theme: ThemeMode::Light,
        ..State::default()
    };
    s.shelf = Some(Rc::new(LibraryShelf(lib.clone())));
    open_path(&mut s, Some(lib), path).expect("open fixture epub");
    s
}

fn runtime(state: State) -> Runtime<State> {
    let mut rt = Runtime::new(
        state,
        view,
        S24_FE,
        Env {
            system_dark: false,
            scale: S24_SCALE,
        },
    );
    rt.frame(0.0);
    rt
}

fn tap(rt: &mut Runtime<State>, x: f32, y: f32) {
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.016);
}

fn tap_key(rt: &mut Runtime<State>, key: &str) {
    let el = find_key(rt, key);
    let (x, y) = centre(&el);
    tap(rt, x, y);
}

fn find_key(rt: &Runtime<State>, key: &str) -> ElementInfo {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("missing element keyed {key:?}"))
}

/// Centre of an element's layout rect in dp (same space as `pointer_down`).
fn centre(el: &ElementInfo) -> (f32, f32) {
    let r = el.rect;
    (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0)
}

fn spot(rt: &Runtime<State>) -> Spot {
    rt.state.book.as_ref().expect("book").at
}

fn page_settings(rt: &Runtime<State>) -> Settings {
    rt.state.page_settings(S24_FE.0, S24_FE.1, 0.0, 0.0)
}

fn chapter_plain_text(chapter: &Chapter) -> String {
    chapter
        .blocks
        .iter()
        .filter_map(|b| match &b.content {
            BlockContent::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn normalize_words(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn visible_page_text(book: &Book, settings: &Settings) -> String {
    let layout = book
        .layout(book.at.chapter, settings)
        .expect("layout for open chapter");
    let page = layout.page_of(book.at.pos);
    let page = layout.pages.get(page).expect("page at spot");
    let mut parts = Vec::new();
    for item in &page.items {
        if let Some((_, text, _)) = layout.fragment(item) {
            parts.push(text);
        }
    }
    parts.join("\n")
}

fn assert_page_has_text(page: &str, label: &str) {
    let norm = normalize_words(page);
    assert!(
        norm.len() >= 20,
        "{label}: expected visible page text, got {norm:?}"
    );
}

fn chapter_byte_offset(chapter: &Chapter, pos: Position) -> usize {
    let mut bytes = 0usize;
    for (i, block) in chapter.blocks.iter().enumerate() {
        if i < pos.block {
            bytes += block.text().map_or(0, str::len) + 1;
        } else if i == pos.block {
            return bytes + pos.byte;
        }
    }
    bytes
}

/// First words on the next page must start at this page's start position in the chapter stream.
fn assert_reading_continues(
    chapter: &Chapter,
    layout: &Layout,
    prev_spot: Spot,
    next_spot: Spot,
    prev_page: &str,
    next_page: &str,
    label: &str,
) {
    assert_page_has_text(prev_page, &format!("{label} (before)"));
    assert_page_has_text(next_page, &format!("{label} (after)"));
    assert_ne!(
        normalize_words(prev_page),
        normalize_words(next_page),
        "{label}: forward tap did not change the page"
    );
    let prev_idx = layout.page_of(prev_spot.pos);
    let next_idx = layout.page_of(next_spot.pos);
    assert_eq!(
        next_idx,
        prev_idx + 1,
        "{label}: forward should move exactly one page within the chapter"
    );
    let join = chapter_byte_offset(chapter, layout.pages[next_idx].start);
    let stream = chapter_plain_text(chapter);
    let ch = normalize_words(&stream);
    let prev = normalize_words(prev_page);
    let next = normalize_words(next_page);
    let tail_len = 80.min(prev.len());
    let tail = &prev[prev.len() - tail_len..];
    let head_len = 80.min(next.len());
    let head = &next[..head_len];
    let before_join = &ch[..join.min(ch.len())];
    assert!(
        before_join.ends_with(tail) || before_join.contains(tail),
        "{label}: previous page tail {tail:?} should appear before join offset {join} in chapter"
    );
    let after_join = &ch[join.min(ch.len())..];
    assert!(
        after_join.starts_with(head),
        "{label}: next page head {head:?} should start at chapter offset {join} (got {after_join:?})"
    );
}

#[test]
fn reader_paging_menu_theme_and_library_restore() {
    let path = fixture_epub();
    assert!(path.is_file(), "missing fixture: {}", path.display());

    let (_dir, lib) = temp_library();
    let mut rt = runtime(open_book(&path, &lib));
    let settings = page_settings(&rt);
    let open_page = visible_page_text(rt.state.book.as_ref().unwrap(), &settings);
    assert_page_has_text(&open_page, "open");

    let mut prev_page = open_page;
    let mut prev_spot = spot(&rt);
    let mut spot_after_two = prev_spot;
    for step in 1..=3 {
        tap(&mut rt, TAP_FORWARD.0, TAP_FORWARD.1);
        let new_spot = spot(&rt);
        assert!(
            new_spot > prev_spot,
            "forward step {step}: spot did not advance"
        );
        let book = rt.state.book.as_ref().unwrap();
        let layout = book
            .layout(book.at.chapter, &page_settings(&rt))
            .expect("layout");
        let page = visible_page_text(book, &page_settings(&rt));
        assert_reading_continues(
            &book.chapters[book.at.chapter],
            &layout,
            prev_spot,
            new_spot,
            &prev_page,
            &page,
            &format!("forward-{step}"),
        );
        prev_page = page;
        prev_spot = new_spot;
        if step == 2 {
            spot_after_two = new_spot;
        }
    }

    tap(&mut rt, TAP_BACK.0, TAP_BACK.1);
    assert_eq!(
        spot(&rt),
        spot_after_two,
        "one back tap after three forwards lands on the same spot as after two forwards"
    );
    let page_p2 = visible_page_text(rt.state.book.as_ref().unwrap(), &page_settings(&rt));
    assert_page_has_text(&page_p2, "after back");

    tap(&mut rt, TAP_MENU.0, TAP_MENU.1);
    assert!(rt.state.menu, "centre tap should open the menu");
    assert!(find_key(&rt, "menu").key.is_some());
    let spot_with_menu = spot(&rt);
    let progress_at_menu = rt.state.book.as_ref().unwrap().progress();

    tap_key(&mut rt, "theme-dark");
    assert_eq!(
        rt.state.theme,
        ThemeMode::Dark,
        "theme-dark chip should select dark mode"
    );
    assert_eq!(
        spot(&rt),
        spot_with_menu,
        "theme change must not move reading position"
    );
    assert!(
        (rt.state.book.as_ref().unwrap().progress() - progress_at_menu).abs() < 1e-6,
        "theme change must not move progress"
    );

    tap(&mut rt, TAP_MENU.0, TAP_MENU.1);
    assert!(!rt.state.menu, "centre tap closes the menu");
    let saved_spot = spot(&rt);

    drop(rt);

    let again = open_book(&path, &lib);
    assert_eq!(
        again.book.as_ref().unwrap().at,
        saved_spot,
        "DoD N4: library restores the saved spot on reopen"
    );
    let rt2 = runtime(again);
    assert_eq!(spot(&rt2), saved_spot, "reopened runtime shows saved spot");
}

/// Galaxy S24 FE physical pixels from logical dp (`S24_SCALE`).
#[expect(
    clippy::cast_possible_truncation,
    reason = "E2E menu chip coords are small dp values × 2.625, far below i32::MAX"
)]
fn dp_to_px(dp: f32) -> i32 {
    (dp * S24_SCALE).round() as i32
}

/// Prints theme chip centres in **physical px** for `scripts/e2e-android.sh` (1080×2340, scale 2.625).
#[test]
fn e2e_android_menu_coords_for_documentation() {
    let path = fixture_epub();
    let (_dir, lib) = temp_library();
    let mut rt = runtime(open_book(&path, &lib));
    tap(&mut rt, TAP_MENU.0, TAP_MENU.1);
    for key in ["theme-light", "theme-sepia", "theme-dark", "theme-oled"] {
        let el = find_key(&rt, key);
        let (x, y) = centre(&el);
        let px = (dp_to_px(x), dp_to_px(y));
        println!("{key}: dp=({x:.1},{y:.1}) px=({px:?})");
    }
}
