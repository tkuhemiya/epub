//! Reading session flags for Android immersive chrome (DoD A1, A5).

#[cfg(target_os = "android")]
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Default idle time without a page turn before the screen may sleep (DoD A5).
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "mirrored in FolioChrome.kt; unit-tested here")
)]
pub const IDLE_MS: u64 = 10 * 60 * 1000;

static READING: AtomicBool = AtomicBool::new(false);
static LAST_TURN_MS: AtomicU64 = AtomicU64::new(0);

/// Called when a book opens successfully.
pub fn on_book_opened() {
    READING.store(true, Ordering::Relaxed);
    touch_turn();
    sync_android_files();
}

/// Called when the reader returns to the home screen.
pub fn on_home() {
    READING.store(false, Ordering::Relaxed);
    sync_android_files();
}

/// Resets the keep-awake idle timer (DoD A5).
pub fn touch_turn() {
    LAST_TURN_MS.store(now_millis(), Ordering::Relaxed);
    sync_android_turn_file();
}

/// Whether the screen should stay on while reading.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "mirrored in FolioChrome.kt; unit-tested here")
)]
#[must_use]
pub fn keep_awake() -> bool {
    READING.load(Ordering::Relaxed) && !idle_expired()
}

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "mirrored in FolioChrome.kt; unit-tested here")
)]
#[must_use]
pub fn reading_session() -> bool {
    READING.load(Ordering::Relaxed)
}

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "mirrored in FolioChrome.kt; unit-tested here")
)]
#[must_use]
pub fn idle_expired() -> bool {
    if !READING.load(Ordering::Relaxed) {
        return false;
    }
    let last = LAST_TURN_MS.load(Ordering::Relaxed);
    last > 0 && now_millis().saturating_sub(last) >= IDLE_MS
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

fn sync_android_files() {
    #[cfg(target_os = "android")]
    if let Some(base) = android_cache_dir() {
        let session = base.join("folio_session");
        if READING.load(Ordering::Relaxed) {
            let _written = std::fs::write(&session, b"reading");
        } else {
            let _removed = std::fs::remove_file(session);
        }
        sync_android_turn_file();
    }
}

fn sync_android_turn_file() {
    #[cfg(target_os = "android")]
    if READING.load(Ordering::Relaxed)
        && let Some(base) = android_cache_dir()
    {
        let turn = base.join("folio_last_turn_ms");
        let ms = LAST_TURN_MS.load(Ordering::Relaxed);
        let _written = std::fs::write(turn, ms.to_string());
    }
}

#[cfg(target_os = "android")]
fn android_cache_dir() -> Option<PathBuf> {
    rune::android::cache_dir()
}

#[cfg(test)]
mod tests {
    use super::{IDLE_MS, idle_expired, keep_awake, on_book_opened, on_home, touch_turn};
    use std::sync::atomic::Ordering;

    // DoD A5
    #[test]
    fn keep_awake_follows_reading_and_idle() {
        on_home();
        assert!(!keep_awake());

        on_book_opened();
        assert!(keep_awake());

        super::LAST_TURN_MS.store(
            super::now_millis().saturating_sub(IDLE_MS + 1),
            Ordering::Relaxed,
        );
        assert!(idle_expired());
        assert!(!keep_awake());

        touch_turn();
        assert!(!idle_expired());
        assert!(keep_awake());

        on_home();
        assert!(!keep_awake());
    }

    // DoD A1
    #[test]
    fn reading_session_tracks_book_open() {
        on_home();
        assert!(!super::reading_session());
        on_book_opened();
        assert!(super::reading_session());
        on_home();
        assert!(!super::reading_session());
    }
}
