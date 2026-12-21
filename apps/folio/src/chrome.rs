//! Rust → Android signal for immersive reading (DoD A1) and keep-awake (DoD A5).

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Ten minutes without a page turn, matching `FolioActivity` (DoD A5).
pub const IDLE_MS: u64 = 10 * 60 * 1000;

/// Written to the Android cache dir while a book is on screen. Kotlin polls this file.
const MARKER: &str = "folio_reading";

thread_local! {
    static IDLE: Cell<Idle> = const { Cell::new(Idle::new()) };
}

/// Last page-turn clock. A page turn resets it; after [`IDLE_MS`] the screen may sleep (DoD A5).
#[derive(Clone, Copy, Debug)]
pub struct Idle {
    reading: bool,
    last_turn_ms: u64,
}

impl Idle {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            reading: false,
            last_turn_ms: 0,
        }
    }

    /// A book opened, or home/activity shown.
    pub fn set_reading(&mut self, reading: bool, now_ms: u64) {
        if reading && !self.reading {
            self.last_turn_ms = now_ms;
        }
        self.reading = reading;
    }

    /// A page turned while reading restarts the ten-minute window.
    pub fn page_turn(&mut self, now_ms: u64) {
        if self.reading {
            self.last_turn_ms = now_ms;
        }
    }

    /// Hide status and navigation bars while a book is on screen (DoD A1).
    #[must_use]
    pub fn hide_system_bars(&self) -> bool {
        hide_system_bars(self.reading)
    }

    /// Keep the screen on until [`IDLE_MS`] after the last page turn (DoD A5).
    #[must_use]
    pub fn keep_screen_on(&self, now_ms: u64) -> bool {
        keep_screen_on(self.reading, now_ms.saturating_sub(self.last_turn_ms))
    }
}

/// Hide status and navigation bars while a book is on screen, not on home or activity (DoD A1).
#[must_use]
pub fn hide_system_bars(reading: bool) -> bool {
    reading
}

/// Keep the screen on while reading, until [`IDLE_MS`] after the last page turn (DoD A5).
#[must_use]
pub fn keep_screen_on(reading: bool, ms_since_turn: u64) -> bool {
    reading && ms_since_turn < IDLE_MS
}

/// Unix milliseconds, for the idle clock.
#[must_use]
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| u64::try_from(d.as_millis()).ok())
        .unwrap_or(0)
}

/// Apply reading vs home, and expire keep-awake if the last turn was too long ago.
pub fn frame(reading: bool, now_ms: u64) {
    with_idle(|idle| {
        idle.set_reading(reading, now_ms);
        apply(idle, now_ms, false);
    });
}

/// A page was turned: restart the keep-awake window (DoD A5).
pub fn page_turn(now_ms: u64) {
    with_idle(|idle| {
        idle.page_turn(now_ms);
        apply(idle, now_ms, true);
    });
}

fn with_idle(f: impl FnOnce(&mut Idle)) {
    IDLE.with(|slot| {
        let mut idle = slot.get();
        f(&mut idle);
        slot.set(idle);
    });
}

fn apply(idle: &Idle, now_ms: u64, force: bool) {
    sync_at(
        cache_dir().as_deref(),
        idle.hide_system_bars(),
        idle.keep_screen_on(now_ms),
        force,
    );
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

/// `awake` is `b"1"` while keep-screen-on should be set, `b"0"` after the idle timeout.
fn sync_at(cache: Option<&Path>, hide_bars: bool, awake: bool, force: bool) {
    let Some(cache) = cache else {
        return;
    };
    let marker = cache.join(MARKER);
    if !hide_bars {
        if marker.exists() {
            let _removed = std::fs::remove_file(&marker);
        }
        return;
    }
    let body: &[u8] = if awake { b"1" } else { b"0" };
    if !force && marker.is_file() && std::fs::read(&marker).is_ok_and(|have| have == body) {
        return;
    }
    // A page turn rewrites even when the body stays `"1"` so Kotlin sees a new mtime.
    let _written = std::fs::write(&marker, body);
}

#[cfg(test)]
mod tests {
    use super::{IDLE_MS, Idle, hide_system_bars, keep_screen_on, sync_at};

    fn tmp(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("folio-chrome-{name}-{}", std::process::id()));
        let _cleared = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    // DoD A1
    #[test]
    fn bars_hide_only_while_reading() {
        assert!(hide_system_bars(true));
        assert!(!hide_system_bars(false));
        assert!(!Idle::new().hide_system_bars());
    }

    // DoD A5
    #[test]
    fn screen_stays_on_until_ten_idle_minutes() {
        assert!(keep_screen_on(true, 0));
        assert!(keep_screen_on(true, IDLE_MS - 1));
        assert!(!keep_screen_on(true, IDLE_MS));
        assert!(!keep_screen_on(false, 0));
    }

    // DoD A5
    #[test]
    fn a_page_turn_restarts_the_idle_timer() {
        let mut idle = Idle::new();
        idle.set_reading(true, 0);
        assert!(idle.keep_screen_on(IDLE_MS - 1));
        idle.page_turn(IDLE_MS - 1);
        assert!(idle.keep_screen_on(IDLE_MS));
        assert!(idle.keep_screen_on(2 * IDLE_MS - 2));
        assert!(!idle.keep_screen_on(2 * IDLE_MS - 1));
        idle.set_reading(false, 2 * IDLE_MS);
        assert!(!idle.keep_screen_on(2 * IDLE_MS));
        assert!(!idle.hide_system_bars());
    }

    // DoD A1, A5
    #[test]
    fn marker_tracks_bars_and_keep_awake() {
        let dir = tmp("marker");
        let marker = dir.join("folio_reading");
        let mut idle = Idle::new();
        idle.set_reading(true, 0);
        sync_at(
            Some(dir.as_path()),
            idle.hide_system_bars(),
            idle.keep_screen_on(0),
            true,
        );
        assert_eq!(std::fs::read(&marker).unwrap(), b"1");
        sync_at(
            Some(dir.as_path()),
            idle.hide_system_bars(),
            idle.keep_screen_on(IDLE_MS),
            false,
        );
        assert_eq!(std::fs::read(&marker).unwrap(), b"0");
        idle.page_turn(IDLE_MS);
        sync_at(
            Some(dir.as_path()),
            idle.hide_system_bars(),
            idle.keep_screen_on(IDLE_MS),
            true,
        );
        assert_eq!(std::fs::read(&marker).unwrap(), b"1");
        idle.set_reading(false, IDLE_MS);
        sync_at(
            Some(dir.as_path()),
            idle.hide_system_bars(),
            idle.keep_screen_on(IDLE_MS),
            true,
        );
        assert!(!marker.exists());
        let _cleared = std::fs::remove_dir_all(dir);
    }
}
