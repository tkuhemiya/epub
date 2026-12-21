//! Rust → Android signal for immersive reading (DoD A1) and keep-awake (DoD A5).

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Ten minutes without a page turn, matching `FolioActivity` (DoD A5).
pub const IDLE_MS: u64 = 10 * 60 * 1000;

/// Written while a book is on screen. Kotlin reads this on resume, focus, first frame,
/// and after a touch or open — not on a timer.
const MARKER: &str = "folio_reading";
/// Kotlin writes its `cacheDir` here (under `filesDir`) before `nativeInit`, so a launcher
/// start still finds a path if `rune::android::cache_dir` is unset.
#[cfg(any(test, target_os = "android"))]
const CACHE_HINT: &str = "folio_cache_dir";

thread_local! {
    static IDLE: Cell<Idle> = const { Cell::new(Idle::new()) };
}

/// What we last wrote to [`MARKER`]. `None` means this process has not written yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OnDisk {
    /// No marker: home or activity (bars visible, screen may sleep).
    Absent,
    /// `b"1"`: keep the screen on.
    Awake,
    /// `b"0"`: reading, but the idle window has expired.
    Sleep,
}

/// Last page-turn clock. A page turn resets it; after [`IDLE_MS`] the screen may sleep (DoD A5).
#[derive(Clone, Copy, Debug)]
pub struct Idle {
    reading: bool,
    last_turn_ms: u64,
    written: Option<OnDisk>,
}

impl Idle {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            reading: false,
            last_turn_ms: 0,
            written: None,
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

    fn desired(&self, now_ms: u64) -> OnDisk {
        if !self.hide_system_bars() {
            OnDisk::Absent
        } else if self.keep_screen_on(now_ms) {
            OnDisk::Awake
        } else {
            OnDisk::Sleep
        }
    }

    /// Write the marker only when hide/awake changed, or on a page turn (new mtime).
    ///
    /// If every path is missing (Android dirs not captured yet), remember nothing so the next
    /// call retries. View stays cheap: no `fs::read`. A successful write to any path counts:
    /// Kotlin reads `cacheDir` then `filesDir`.
    pub fn sync(&mut self, dirs: &[PathBuf], now_ms: u64, force: bool) {
        let want = self.desired(now_ms);
        let bump_mtime = force && want != OnDisk::Absent;
        if self.written == Some(want) && !bump_mtime {
            return;
        }
        if dirs.is_empty() {
            return;
        }
        let mut ok = false;
        for dir in dirs {
            if write_marker(dir, want) {
                ok = true;
            }
        }
        if ok {
            self.written = Some(want);
        }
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
        idle.sync(&marker_dirs(), now_ms, false);
    });
}

/// A page was turned: restart the keep-awake window (DoD A5).
pub fn page_turn(now_ms: u64) {
    with_idle(|idle| {
        idle.page_turn(now_ms);
        idle.sync(&marker_dirs(), now_ms, true);
    });
}

fn with_idle(f: impl FnOnce(&mut Idle)) {
    IDLE.with(|slot| {
        let mut idle = slot.get();
        f(&mut idle);
        slot.set(idle);
    });
}

/// Kotlin `cacheDir` (from the hint or Rune) and `filesDir`, de-duplicated.
///
/// Last-book-on-launch already needs both Rune dirs for `AppDirs`, so a missing
/// `cache_dir()` is unlikely; writing both still covers a cache/files mismatch.
fn marker_dirs() -> Vec<PathBuf> {
    #[cfg(target_os = "android")]
    {
        let files = rune::android::files_dir();
        let cache = files
            .as_deref()
            .and_then(read_cache_hint)
            .or_else(rune::android::cache_dir);
        let mut dirs = Vec::new();
        for dir in [cache, files].into_iter().flatten() {
            if !dirs.contains(&dir) {
                dirs.push(dir);
            }
        }
        dirs
    }
    #[cfg(not(target_os = "android"))]
    {
        Vec::new()
    }
}

#[cfg(any(test, target_os = "android"))]
fn read_cache_hint(files: &Path) -> Option<PathBuf> {
    let text = std::fs::read_to_string(files.join(CACHE_HINT)).ok()?;
    let path = PathBuf::from(text.trim());
    path.is_absolute().then_some(path)
}

fn write_marker(cache: &Path, want: OnDisk) -> bool {
    let _created = std::fs::create_dir_all(cache);
    let marker = cache.join(MARKER);
    match want {
        OnDisk::Absent => match std::fs::remove_file(&marker) {
            Ok(()) => true,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => true,
            Err(_) => false,
        },
        OnDisk::Awake => std::fs::write(&marker, b"1").is_ok(),
        OnDisk::Sleep => std::fs::write(&marker, b"0").is_ok(),
    }
}

#[cfg(test)]
mod tests {
    use super::{IDLE_MS, Idle, hide_system_bars, keep_screen_on, read_cache_hint};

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

    // DoD A1, A5: last-book-on-launch and a VIEW both start reading with no page turn yet.
    #[test]
    fn a_book_already_open_writes_the_keep_awake_marker() {
        let dir = tmp("launch");
        let marker = dir.join("folio_reading");
        let mut idle = Idle::new();
        idle.set_reading(true, 1_000);
        idle.sync(std::slice::from_ref(&dir), 1_000, false);
        assert_eq!(std::fs::read(&marker).unwrap(), b"1");
        let _cleared = std::fs::remove_dir_all(dir);
    }

    // DoD A1, A5: init may run before Rune captures cache_dir; the next sync must still write.
    #[test]
    fn sync_retries_when_the_cache_dir_appears() {
        let dir = tmp("retry");
        let mut idle = Idle::new();
        idle.set_reading(true, 0);
        idle.sync(&[], 0, false);
        assert!(!dir.join("folio_reading").exists());
        idle.sync(std::slice::from_ref(&dir), 0, false);
        assert_eq!(std::fs::read(dir.join("folio_reading")).unwrap(), b"1");
        let _cleared = std::fs::remove_dir_all(dir);
    }

    // DoD A1, A5
    #[test]
    fn marker_tracks_bars_and_keep_awake() {
        let dir = tmp("marker");
        let marker = dir.join("folio_reading");
        let mut idle = Idle::new();
        idle.set_reading(true, 0);
        idle.sync(std::slice::from_ref(&dir), 0, false);
        assert_eq!(std::fs::read(&marker).unwrap(), b"1");
        std::fs::write(&marker, b"SENTINEL").unwrap();
        idle.sync(std::slice::from_ref(&dir), 0, false);
        assert_eq!(
            std::fs::read(&marker).unwrap(),
            b"SENTINEL",
            "unchanged view must not touch the file"
        );
        idle.sync(std::slice::from_ref(&dir), IDLE_MS, false);
        assert_eq!(std::fs::read(&marker).unwrap(), b"0");
        idle.page_turn(IDLE_MS);
        idle.sync(std::slice::from_ref(&dir), IDLE_MS, true);
        assert_eq!(std::fs::read(&marker).unwrap(), b"1");
        idle.set_reading(false, IDLE_MS);
        idle.sync(std::slice::from_ref(&dir), IDLE_MS, false);
        assert!(!marker.exists());
        let _cleared = std::fs::remove_dir_all(dir);
    }

    // DoD A1, A5: Kotlin writes cacheDir under filesDir before nativeInit.
    #[test]
    fn cache_hint_reads_the_kotlin_path() {
        let files = tmp("hint-files");
        let cache = tmp("hint-cache");
        std::fs::write(files.join("folio_cache_dir"), cache.to_str().unwrap()).unwrap();
        assert_eq!(read_cache_hint(&files).as_deref(), Some(cache.as_path()));
        let _cleared_files = std::fs::remove_dir_all(files);
        let _cleared_cache = std::fs::remove_dir_all(cache);
    }

    // DoD A1, A5
    #[test]
    fn sync_creates_a_missing_marker_directory() {
        let dir = tmp("parent").join("not-yet");
        let mut idle = Idle::new();
        idle.set_reading(true, 0);
        idle.sync(std::slice::from_ref(&dir), 0, false);
        assert_eq!(std::fs::read(dir.join("folio_reading")).unwrap(), b"1");
        let _cleared = std::fs::remove_dir_all(dir.parent().unwrap());
    }

    // DoD A1, A5: Kotlin may read cacheDir or filesDir; one successful write is enough.
    #[test]
    fn sync_writes_every_marker_directory() {
        let cache = tmp("both-cache");
        let files = tmp("both-files");
        let mut idle = Idle::new();
        idle.set_reading(true, 0);
        idle.sync(&[cache.clone(), files.clone()], 0, false);
        assert_eq!(std::fs::read(cache.join("folio_reading")).unwrap(), b"1");
        assert_eq!(std::fs::read(files.join("folio_reading")).unwrap(), b"1");
        let _cleared_cache = std::fs::remove_dir_all(cache);
        let _cleared_files = std::fs::remove_dir_all(files);
    }
}
