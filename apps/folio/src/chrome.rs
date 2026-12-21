//! Rust → Kotlin signal for immersive reading (DoD A1): one session marker file.

#[cfg(target_os = "android")]
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

static READING: AtomicBool = AtomicBool::new(false);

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

#[cfg(target_os = "android")]
fn sync_session_file(reading: bool) {
    if let Some(base) = android_cache_dir() {
        let session = base.join("folio_session");
        if reading {
            let _written = std::fs::write(&session, b"reading");
        } else {
            let _removed = std::fs::remove_file(session);
        }
    }
}

#[cfg(not(target_os = "android"))]
fn sync_session_file(_reading: bool) {}

#[cfg(target_os = "android")]
fn android_cache_dir() -> Option<PathBuf> {
    rune::android::cache_dir()
}
