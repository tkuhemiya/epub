//! What Rust asks of Android, and what Android tells Rust, through small files in the app's cache
//! folder. Rune draws the app; these are the things only an Android activity can do: immersive
//! mode (DoD A1), keep-awake (A5), Do Not Disturb (A2, A3), the backlight (V7), rotation (I5),
//! volume keys (I2), the touch guard (I3) and the dictionary.
//!
//! `folio_state` holds `key=value` lines. It is replaced whole, and only when something changed;
//! `FolioActivity` watches the folder, so nothing polls.

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use folio_core::{Controls, Quiet};
use folio_ui::State;

/// Ten minutes without a page turn (DoD A5). `FolioActivity` counts them, since a page being
/// read draws no frames for Rust to notice them in.
pub const IDLE_MS: u64 = 10 * 60 * 1000;

const STATE: &str = "folio_state";
/// Written by Android: the time zone's name, and the light sensor's last reading in lux.
const ZONE: &str = "folio_zone";
const LIGHT: &str = "folio_light";

/// What the app wants of the phone now.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Wishes {
    /// A book is on screen: bars hidden, screen kept on, volume keys taken.
    pub reading: bool,
    /// Nothing is over the page, so stray touches are worth guarding against.
    pub bare: bool,
    pub quiet: Quiet,
    pub controls: Controls,
    /// The backlight, 0.0 to 1.0. None leaves it to the phone.
    pub backlight: Option<f32>,
    /// Counts page turns: each new number keeps the screen on for another ten minutes.
    pub turns: u64,
    /// A counter and the words to look up, so the same word can be looked up twice.
    pub look_up: (u64, String),
}

impl Wishes {
    /// Reads the wishes off the app's state, leaving the counters alone.
    fn follow(&mut self, s: &State) {
        self.reading = s.reading_chrome();
        self.bare = s.bare_page();
        self.quiet = Quiet {
            on: s.prefs.quiet.on && self.reading,
            ..s.prefs.quiet
        };
        self.controls = s.prefs.controls;
        self.backlight = s.prefs.light.backlight();
    }

    fn to_text(&self) -> String {
        let flag = |on: bool| if on { "1" } else { "0" }.to_owned();
        let volume = match (self.controls.volume_keys, self.controls.volume_inverted) {
            (false, _) => "off",
            (true, false) => "on",
            (true, true) => "inverted",
        };
        let backlight = self
            .backlight
            .map_or("phone".to_owned(), |b| format!("{b:.3}"));
        [
            ("reading", flag(self.reading)),
            ("bare", flag(self.bare)),
            ("quiet", flag(self.quiet.on)),
            ("starred", flag(self.quiet.starred)),
            ("alarms", flag(self.quiet.alarms)),
            ("backlight", backlight),
            ("orientation", self.controls.orientation.id().to_owned()),
            ("volume", volume.to_owned()),
            ("idle", IDLE_MS.to_string()),
            ("turns", self.turns.to_string()),
            ("lookup", format!("{} {}", self.look_up.0, self.look_up.1)),
        ]
        .iter()
        .flat_map(|(key, value)| [*key, "=", value.as_str(), "\n"])
        .collect()
    }
}

/// The wishes, and the text last written of them.
#[derive(Debug, Default)]
struct Bridge {
    wishes: Wishes,
    written: Option<String>,
}

impl Bridge {
    /// Writes the state file if it changed. With no folder yet (Android hasn't said where it
    /// is), remembers nothing, so the next call tries again.
    fn sync(&mut self, cache: Option<&Path>) {
        let text = self.wishes.to_text();
        if self.written.as_ref() == Some(&text) {
            return;
        }
        let Some(cache) = cache else { return };
        let new = cache.join(".folio_state.new");
        let written = std::fs::write(&new, &text)
            .and_then(|()| std::fs::rename(&new, cache.join(STATE)))
            .is_ok();
        self.written = written.then_some(text);
    }
}

thread_local! {
    static BRIDGE: RefCell<Bridge> = RefCell::default();
}

fn with_bridge(change: impl FnOnce(&mut Wishes)) {
    BRIDGE.with_borrow_mut(|b| {
        change(&mut b.wishes);
        b.sync(cache_dir().as_deref());
    });
}

/// Called for every frame the app builds.
pub fn follow(s: &State) {
    with_bridge(|w| w.follow(s));
}

/// A page was turned: keep the screen on for another ten minutes (DoD A5).
pub fn page_turn() {
    with_bridge(|w| w.turns += 1);
}

/// Opens the phone's own dictionary, or whatever app handles words, on `word`.
pub fn look_up(word: &str) {
    let word: Vec<&str> = word.split_whitespace().take(12).collect();
    with_bridge(|w| w.look_up = (w.look_up.0 + 1, word.join(" ")));
}

fn told(file: &str) -> Option<String> {
    let text = std::fs::read_to_string(cache_dir()?.join(file)).ok()?;
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

/// The light in the room, in lux (R2).
pub fn ambient_light() -> Option<String> {
    told(LIGHT)
}

/// The phone's time zone name (V6).
pub fn time_zone() -> Option<String> {
    told(ZONE).or_else(|| {
        // A desktop keeps it as a link into the zone database.
        let link = std::fs::read_link("/etc/localtime").ok()?;
        let name = link.to_str()?.split_once("zoneinfo/")?.1;
        Some(name.to_owned())
    })
}

fn cache_dir() -> Option<PathBuf> {
    #[cfg(target_os = "android")]
    {
        rune::android::cache_dir()
    }
    #[cfg(not(target_os = "android"))]
    {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{Bridge, STATE, Wishes};
    use folio_ui::{Book, State};
    use std::collections::HashMap;

    const KOTLIN: &str = include_str!("../android/kotlin/app/folio/Wishes.kt");

    fn reading() -> State {
        let mut s = State::default();
        s.show_book(Book::new(
            "a".into(),
            "A".into(),
            Vec::new(),
            HashMap::new(),
        ));
        s
    }

    fn wishes(s: &State) -> Wishes {
        let mut w = Wishes::default();
        w.follow(s);
        w
    }

    // DoD A1, A5, I2, I3: the bars, the screen and the keys are only taken for a book.
    #[test]
    fn only_a_book_on_screen_counts_as_reading() {
        assert!(!wishes(&State::default()).reading);
        let mut s = reading();
        let w = wishes(&s);
        assert!(w.reading && w.bare);
        s.menu = true;
        let w = wishes(&s);
        assert!(w.reading && !w.bare, "the menu's buttons aren't guarded");
        s.open_activity();
        assert!(!wishes(&s).reading);
    }

    // DoD A2: Do Not Disturb ends with the book.
    #[test]
    fn silence_ends_with_the_book() {
        let mut s = reading();
        assert!(!wishes(&s).quiet.on);
        s.prefs.quiet.on = true;
        assert!(wishes(&s).quiet.on);
        s.go_home();
        assert!(!wishes(&s).quiet.on);
    }

    // Every key Rust writes is one Kotlin reads.
    #[test]
    fn both_sides_agree_on_the_keys() {
        for line in Wishes::default().to_text().lines() {
            let (key, _) = line.split_once('=').unwrap();
            assert!(
                KOTLIN.contains(&format!("\"{key}\"")),
                "Kotlin ignores {key}"
            );
        }
    }

    // DoD Q1, A5: written once per change, and not lost when the folder appears late.
    #[test]
    fn the_state_file_changes_only_when_a_wish_does() {
        let dir = std::env::temp_dir().join(format!("folio-chrome-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join(STATE);
        let mut b = Bridge::default();
        b.wishes.follow(&reading());
        b.sync(None);
        b.sync(Some(&dir));
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("reading=1\n") && text.contains("turns=0\n"));
        std::fs::write(&file, "untouched").unwrap();
        b.sync(Some(&dir));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "untouched");
        b.wishes.turns += 1;
        b.sync(Some(&dir));
        assert!(
            std::fs::read_to_string(&file)
                .unwrap()
                .contains("turns=1\n")
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}
