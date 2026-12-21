//! Rust → Kotlin signal for immersive reading (DoD A1): one session marker file.

#[cfg(any(target_os = "android", test))]
use std::path::Path;
#[cfg(target_os = "android")]
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

static READING: AtomicBool = AtomicBool::new(false);

/// Drop a stale `folio_session` after process death before UI reads cache (DoD A1).
pub fn clear_stale_session_at_startup() {
    READING.store(false, Ordering::Relaxed);
    #[cfg(target_os = "android")]
    if let Some(base) = android_cache_dir() {
        remove_session_marker(&base);
    }
}

/// A book opened successfully; tell the host to hide system bars.
pub fn on_book_opened() {
    set_reading(true);
}

/// Returned to the home screen with no open book.
pub fn on_home() {
    set_reading(false);
}

fn set_reading(reading: bool) {
    if READING.swap(reading, Ordering::Relaxed) == reading {
        return;
    }
    sync_session_file(reading);
}

#[cfg(any(target_os = "android", test))]
fn remove_session_marker(cache_dir: &Path) {
    let _removed = std::fs::remove_file(cache_dir.join("folio_session"));
}

#[cfg(target_os = "android")]
fn sync_session_file(reading: bool) {
    if let Some(base) = android_cache_dir() {
        if reading {
            let session = base.join("folio_session");
            let _written = std::fs::write(&session, b"reading");
        } else {
            remove_session_marker(&base);
        }
    }
}

#[cfg(not(target_os = "android"))]
fn sync_session_file(_reading: bool) {}

#[cfg(target_os = "android")]
fn android_cache_dir() -> Option<PathBuf> {
    rune::android::cache_dir()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::remove_session_marker;

    // DoD A1
    #[test]
    fn stale_session_marker_file_is_removed_at_startup() {
        let dir = std::env::temp_dir().join("folio-chrome-test");
        let _created = std::fs::create_dir_all(&dir);
        let session = dir.join("folio_session");
        std::fs::write(&session, b"reading").expect("write marker");
        remove_session_marker(Path::new(&dir));
        assert!(!session.exists());
        let _cleaned = std::fs::remove_dir_all(dir);
    }
}
