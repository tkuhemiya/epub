//! Every rendering requirement, drawn without a display and compared with the picture kept in
//! `snapshots/` (DoD Q6).
//!
//! After a change that is meant to look different, look at the new pictures, then keep them:
//! `FOLIO_ACCEPT=1 cargo test -p folio --test snapshots`.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The scene, the window it is drawn in, and what it is there to show.
const SCENES: &[(&str, &str, &str)] = &[
    ("type-default", PHONE, "T1, T4, T7, T9, T10"),
    ("type-default", LANDSCAPE, "T5"),
    ("type-small", PHONE, "T2"),
    ("type-large", PHONE, "T2"),
    ("face-literata", PHONE, "T3, T11"),
    ("face-source-serif", PHONE, "T3, T11"),
    ("face-garamond", PHONE, "T3, T11"),
    ("face-source-sans", PHONE, "T3, T11"),
    ("face-inter", PHONE, "T3, T11"),
    ("face-atkinson", PHONE, "T3, T11"),
    ("type-tight", PHONE, "T4"),
    ("type-loose", PHONE, "T4"),
    ("type-spaced-letters", PHONE, "T6"),
    ("type-justified", PHONE, "T7, T8"),
    ("type-paragraph-gaps", PHONE, "T9"),
    ("type-wide-margins", PHONE, "T10"),
    ("type-dark", PHONE, "V1, V4"),
    ("type-scrolled", PHONE, "N1"),
    ("warm", PHONE, "V5"),
    ("css-box", PHONE, "L2"),
    ("css-text", PHONE, "L2"),
    ("css-fonts", PHONE, "L1, L2"),
    ("css-display", PHONE, "L2"),
    ("css-floats", PHONE, "L2"),
    ("css-breaks", PHONE, "L2"),
    ("css-selectors", PHONE, "L2"),
    ("css-tables", PHONE, "L1, L2"),
    ("css-svg", PHONE, "L1"),
    ("css-kitchen-sink", PHONE, "L2, T14"),
    ("css-kitchen-sink-mine", PHONE, "T14"),
    ("css-broken", PHONE, "L3"),
    ("css-broken-plain", PHONE, "L3"),
];

const PHONE: &str = "412x892";
const LANDSCAPE: &str = "892x412";

/// Graphics drivers smooth edges a little differently, so a pixel counts only when a channel is
/// this far off, and a picture fails only when more than one pixel in a thousand is.
const FAR_OFF: u8 = 64;
const ALLOWED_PER_THOUSAND: usize = 1;

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("snapshots")
}

fn name_of(scene: &str, size: &str) -> String {
    let turned = if size == LANDSCAPE { "-landscape" } else { "" };
    format!("{scene}{turned}.png")
}

/// Draws a scene into `new`.
fn draw(scene: &str, size: &str, new: &Path) -> Result<(), String> {
    let output = Command::new(env!("CARGO_BIN_EXE_folio"))
        .args(["--scene", scene, "--size", size, "--scale", "1", "--settle"])
        .arg("--snap")
        .arg(new)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .map_err(|e| e.to_string())?;
    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).into_owned())
    }
}

/// What is wrong with a scene's picture, or None.
fn check((scene, size, shows): (&str, &str, &str), drawn: &Path, accept: bool) -> Option<String> {
    let name = name_of(scene, size);
    let (new, kept) = (drawn.join(&name), folder().join(&name));
    if let Err(why) = draw(scene, size, &new) {
        return Some(format!("{name}: didn't render: {why}"));
    }
    if accept {
        return std::fs::copy(&new, &kept)
            .err()
            .map(|e| format!("{name}: can't be kept: {e}"));
    }
    let read = |path: &Path| {
        let bytes = std::fs::read(path).ok()?;
        rune::image::png_rgba8(&bytes).ok()
    };
    let (Some(new_image), Some(old_image)) = (read(&new), read(&kept)) else {
        return Some(format!("{name}: no snapshot to compare with"));
    };
    if (new_image.width(), new_image.height()) != (old_image.width(), old_image.height()) {
        return Some(format!("{name}: a different size"));
    }
    let pixels = new_image.as_raw().as_chunks::<4>().0.iter();
    let total = pixels.len();
    let off = pixels
        .zip(old_image.as_raw().as_chunks::<4>().0)
        .filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > FAR_OFF))
        .count();
    (off * 1000 > total * ALLOWED_PER_THOUSAND).then(|| {
        format!(
            "{name} ({shows}): {off} of {total} pixels differ; compare {} with {}",
            new.display(),
            kept.display()
        )
    })
}

#[test]
fn every_rendering_requirement_looks_as_it_did() {
    let accept = std::env::var_os("FOLIO_ACCEPT").is_some();
    let drawn = Path::new(env!("CARGO_TARGET_TMPDIR")).join("snapshots");
    std::fs::create_dir_all(&drawn).unwrap();
    std::fs::create_dir_all(folder()).unwrap();
    let next = AtomicUsize::new(0);
    let work = || {
        let mut problems = Vec::new();
        while let Some(scene) = SCENES.get(next.fetch_add(1, Ordering::Relaxed)) {
            problems.extend(check(*scene, &drawn, accept));
        }
        problems
    };
    let problems: Vec<String> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..4).map(|_| scope.spawn(work)).collect();
        workers
            .into_iter()
            .flat_map(|w| w.join().unwrap())
            .collect()
    });
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// A picture nothing draws any more would only mislead.
#[test]
fn every_snapshot_belongs_to_a_scene() {
    let names: Vec<String> = SCENES.iter().map(|(s, size, _)| name_of(s, size)).collect();
    for entry in std::fs::read_dir(folder()).unwrap().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        assert!(names.contains(&name), "{name} has no scene");
    }
}
