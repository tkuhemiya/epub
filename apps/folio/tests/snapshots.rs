//! Every rendering requirement, drawn without a display and compared with what `snapshots.txt`
//! says it looked like (DoD Q6).
//!
//! After a change that is meant to look different, look at the new pictures in
//! `target/tmp/snapshots/`, then keep them: `FOLIO_ACCEPT=1 cargo test -p folio --test snapshots`.

use std::path::Path;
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

/// What is kept of a picture is how bright each square this many pixels across is, on average.
/// It is a line of text instead of a file of pixels, and hardly notices that graphics drivers
/// smooth edges a little differently.
const SQUARE: usize = 12;
/// A square has changed when its brightness is this far off, of 255...
const FAR_OFF: u8 = 4;
/// ...and a picture when more than this many of its squares in a thousand have.
const ALLOWED_PER_THOUSAND: usize = 3;
/// The whole picture's red, green and blue may be this far off, which tells a change of hue.
const HUE_OFF: u8 = 2;

const KEPT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/snapshots.txt");

fn name_of(scene: &str, size: &str) -> String {
    let turned = if size == LANDSCAPE { "-landscape" } else { "" };
    format!("{scene}{turned}")
}

/// What a picture looks like, in few enough numbers to keep as text.
#[derive(Debug, PartialEq)]
struct Likeness {
    /// Squares in a row.
    across: usize,
    /// The average of each channel.
    hue: Vec<u8>,
    squares: Vec<u8>,
}

fn average(values: impl Iterator<Item = u8>) -> u8 {
    let (sum, count) = values.fold((0, 0), |(s, n), v| (s + usize::from(v), n + 1));
    u8::try_from(sum / count).unwrap_or(u8::MAX)
}

impl Likeness {
    fn of(rgba: &[u8], width: usize) -> Self {
        let pixels = rgba.as_chunks::<4>().0;
        let height = pixels.len() / width;
        let bright = |x: usize, y: usize| {
            let [r, g, b, _] = pixels[y * width + x].map(usize::from);
            u8::try_from((3 * r + 6 * g + b) / 10).unwrap_or(u8::MAX)
        };
        let squares = (0..height).step_by(SQUARE).flat_map(|top| {
            (0..width).step_by(SQUARE).map(move |left| {
                let rows = top..height.min(top + SQUARE);
                average(
                    rows.flat_map(|y| (left..width.min(left + SQUARE)).map(move |x| bright(x, y))),
                )
            })
        });
        Self {
            across: width.div_ceil(SQUARE),
            hue: (0..3)
                .map(|c| average(pixels.iter().map(|p| p[c])))
                .collect(),
            squares: squares.collect(),
        }
    }

    fn to_text(&self) -> String {
        let hex = |bytes: &[u8]| {
            let pairs: Vec<String> = bytes.iter().map(|b| format!("{b:02x}")).collect();
            pairs.concat()
        };
        format!("{} {} {}", self.across, hex(&self.hue), hex(&self.squares))
    }

    fn from_text(text: &str) -> Option<Self> {
        let bytes = |hex: &str| -> Option<Vec<u8>> {
            let pairs = hex.as_bytes().chunks(2).map(std::str::from_utf8);
            pairs
                .map(|pair| u8::from_str_radix(pair.ok()?, 16).ok())
                .collect()
        };
        let mut parts = text.split(' ');
        Some(Self {
            across: parts.next()?.parse().ok()?,
            hue: bytes(parts.next()?)?,
            squares: bytes(parts.next()?)?,
        })
    }

    /// How this differs from the picture kept, or None.
    fn change(&self, kept: &Self) -> Option<String> {
        if (self.across, self.squares.len()) != (kept.across, kept.squares.len()) {
            return Some("a different size".to_owned());
        }
        let hues = self.hue.iter().zip(&kept.hue);
        if hues.clone().any(|(a, b)| a.abs_diff(*b) > HUE_OFF) {
            return Some(format!("its colour was {:?}, is {:?}", kept.hue, self.hue));
        }
        let squares = self.squares.iter().zip(&kept.squares).enumerate();
        let off: Vec<usize> = squares
            .filter(|(_, (a, b))| a.abs_diff(**b) > FAR_OFF)
            .map(|(i, _)| i)
            .collect();
        let first = off.first()?;
        let (x, y) = (first % self.across * SQUARE, first / self.across * SQUARE);
        (off.len() * 1000 > self.squares.len() * ALLOWED_PER_THOUSAND).then(|| {
            format!(
                "{} of {} squares differ, the first at {x}, {y}",
                off.len(),
                self.squares.len()
            )
        })
    }
}

/// Draws a scene into a file, and says what it looks like.
fn draw(scene: &str, size: &str, new: &Path) -> Result<Likeness, String> {
    let output = Command::new(env!("CARGO_BIN_EXE_folio"))
        .args(["--scene", scene, "--size", size, "--scale", "1", "--settle"])
        .arg("--snap")
        .arg(new)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    let bytes = std::fs::read(new).map_err(|e| e.to_string())?;
    let image = rune::image::png_rgba8(&bytes).map_err(|_| "not a picture".to_owned())?;
    let width = usize::try_from(image.width()).map_err(|e| e.to_string())?;
    Ok(Likeness::of(image.as_raw(), width))
}

#[test]
fn every_rendering_requirement_looks_as_it_did() {
    let drawn = Path::new(env!("CARGO_TARGET_TMPDIR")).join("snapshots");
    std::fs::create_dir_all(&drawn).unwrap();
    let next = AtomicUsize::new(0);
    let work = || {
        let mut done = Vec::new();
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            let Some((scene, size, _)) = SCENES.get(i) else {
                return done;
            };
            let new = drawn.join(name_of(scene, size)).with_extension("png");
            done.push((i, draw(scene, size, &new)));
        }
    };
    let mut pictures: Vec<_> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..4).map(|_| scope.spawn(work)).collect();
        workers
            .into_iter()
            .flat_map(|w| w.join().unwrap())
            .collect()
    });
    pictures.sort_by_key(|(i, _)| *i);
    if std::env::var_os("FOLIO_ACCEPT").is_some() {
        let lines = pictures.into_iter().map(|(i, picture)| {
            let (scene, size, _) = SCENES[i];
            format!("{} {}\n", name_of(scene, size), picture.unwrap().to_text())
        });
        std::fs::write(KEPT, lines.collect::<String>()).unwrap();
        return;
    }
    let text = std::fs::read_to_string(KEPT).unwrap();
    let kept: Vec<_> = text.lines().filter_map(|l| l.split_once(' ')).collect();
    let problems: Vec<String> = pictures
        .into_iter()
        .filter_map(|(i, picture)| {
            let (scene, size, shows) = SCENES[i];
            let name = name_of(scene, size);
            let old = kept.iter().find(|(n, _)| *n == name);
            let why = match (picture, old.and_then(|(_, t)| Likeness::from_text(t))) {
                (Err(why), _) => format!("didn't render: {why}"),
                (_, None) => "nothing kept to compare with".to_owned(),
                (Ok(new), Some(old)) => new.change(&old)?,
            };
            Some(format!("{name} ({shows}): {why}"))
        })
        .collect();
    assert!(
        problems.is_empty(),
        "{}\nThe new pictures are in {}",
        problems.join("\n"),
        drawn.display()
    );
    // A line nothing draws any more would only mislead.
    assert_eq!(kept.len(), SCENES.len(), "a line has no scene");
}

/// The numbers kept have to notice what an eye would: text a pixel lower, a word gone, a new
/// colour.
#[test]
fn a_likeness_notices_small_changes() {
    const WIDTH: usize = 240;
    const LINE: usize = 25;
    // Lines of "text": strokes two pixels wide, ten tall, every fifth pixel.
    let page = |drop: usize, words: usize, ink: [u8; 4]| -> Vec<u8> {
        let pixel = |i: usize| {
            let (x, y) = (i % WIDTH, i / WIDTH);
            let line = (y + LINE - drop) % LINE < 10;
            let word = y / LINE * 6 + x / 40 < words;
            let stroke = line && word && x % 5 < 2;
            if stroke { ink } else { [247, 245, 240, 255] }
        };
        (0..WIDTH * LINE * 20).flat_map(pixel).collect()
    };
    let black = [26, 26, 26, 255];
    let kept = Likeness::of(&page(0, 120, black), WIDTH);
    assert_eq!(Likeness::from_text(&kept.to_text()).as_ref(), Some(&kept));
    let change = |rgba: Vec<u8>| Likeness::of(&rgba, WIDTH).change(&kept);
    assert_eq!(change(page(0, 120, black)), None);
    assert!(change(page(1, 120, black)).is_some(), "a pixel lower");
    assert!(change(page(0, 119, black)).is_some(), "a word gone");
    assert!(
        change(page(0, 120, [26, 26, 90, 255])).is_some(),
        "blue ink"
    );
}
