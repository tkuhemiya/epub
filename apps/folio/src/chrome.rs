//! Rust → Kotlin signal for immersive reading (DoD A1): one session marker file.

#[cfg(any(target_os = "android", test))]
use std::path::Path;
#[cfg(target_os = "android")]
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

static READING: AtomicBool = AtomicBool::new(false);

/// Drop a stale `folio_session` after process death before UI reads cache (DoD A1).
pub fn clear_stale_session_at_startup() {
    #[cfg(target_os = "android")]
    {
        clear_stale_session(android_cache_dir().as_deref());
        return;
    }
    #[cfg(not(target_os = "android"))]
    READING.store(false, Ordering::Relaxed);
}

#[cfg(any(target_os = "android", test))]
fn clear_stale_session(cache: Option<&Path>) {
    READING.store(false, Ordering::Relaxed);
    if let Some(base) = cache {
        remove_session_marker(base);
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

    use super::{clear_stale_session, remove_session_marker};

    // DoD A1
    #[test]
    fn startup_clears_stale_session_marker_file() {
        let dir = std::env::temp_dir().join(format!("folio-chrome-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("tmpdir");
        let session = dir.join("folio_session");
        std::fs::write(&session, b"reading").expect("write marker");
        clear_stale_session(Some(Path::new(&dir)));
        assert!(!session.exists());
        std::fs::remove_dir_all(dir).expect("clean tmpdir");
    }

    // DoD A1
    #[test]
    fn remove_session_marker_deletes_file() {
        let dir = std::env::temp_dir().join(format!("folio-chrome-rm-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("tmpdir");
        let session = dir.join("folio_session");
        std::fs::write(&session, b"reading").expect("write marker");
        remove_session_marker(Path::new(&dir));
        assert!(!session.exists());
        std::fs::remove_dir_all(dir).expect("clean tmpdir");
    }
}
