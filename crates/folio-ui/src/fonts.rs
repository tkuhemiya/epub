//! The bundled text faces (DoD T11), and their x-heights read from each font's OS/2 table, so
//! every face is sized to the same x-height (T3).

use std::cell::RefCell;
use std::collections::HashMap;

use folio_core::{Face, ImportedFace, Typography};
use rune::Family;
use rune::text::{TextSystem, measure};
use rune::tok::TextStyle;

// `static`, not `const`: a constant is copied to wherever it is used, and the fonts are 6 MB.
static LITERATA: &[u8] = include_bytes!("../fonts/Literata.ttf");
static LITERATA_ITALIC: &[u8] = include_bytes!("../fonts/Literata-Italic.ttf");
static SOURCE_SERIF: &[u8] = include_bytes!("../fonts/SourceSerif4.ttf");
static SOURCE_SERIF_ITALIC: &[u8] = include_bytes!("../fonts/SourceSerif4-Italic.ttf");
static GARAMOND: &[u8] = include_bytes!("../fonts/EBGaramond.ttf");
static GARAMOND_ITALIC: &[u8] = include_bytes!("../fonts/EBGaramond-Italic.ttf");
static SOURCE_SANS: &[u8] = include_bytes!("../fonts/SourceSans3.ttf");
static SOURCE_SANS_ITALIC: &[u8] = include_bytes!("../fonts/SourceSans3-Italic.ttf");
static INTER: &[u8] = include_bytes!("../fonts/Inter.ttf");
static INTER_ITALIC: &[u8] = include_bytes!("../fonts/Inter-Italic.ttf");
static ATKINSON: &[u8] = include_bytes!("../fonts/AtkinsonHyperlegibleNext.ttf");
static ATKINSON_ITALIC: &[u8] = include_bytes!("../fonts/AtkinsonHyperlegibleNext-Italic.ttf");

/// Every font file, for `AppSpec::fonts` and `rune::text::with_fonts`. They replace Rune's
/// built-in Inter, so Inter is here too.
pub static FONTS: &[&[u8]] = &[
    INTER,
    INTER_ITALIC,
    LITERATA,
    LITERATA_ITALIC,
    SOURCE_SERIF,
    SOURCE_SERIF_ITALIC,
    GARAMOND,
    GARAMOND_ITALIC,
    SOURCE_SANS,
    SOURCE_SANS_ITALIC,
    ATKINSON,
    ATKINSON_ITALIC,
];

/// The sans and mono families for `AppSpec::families`: Inter for the app's own text, the
/// platform's monospace for code.
pub const FAMILIES: (&str, &str) = ("Inter", "ui-monospace");

/// Registers the bundled faces for measuring outside a window (the CLI, tests) until dropped.
pub fn measuring_fonts() -> rune::text::FontsGuard {
    rune::text::with_fonts(FONTS, FAMILIES)
}

/// Runs `f` with a new text engine of its own, as a window's view runs. Unlike measuring under
/// [`measuring_fonts`], nothing leaves its cache part-way because of how many calls came before.
/// Not for a thread that holds a [`measuring_fonts`] guard, which would win.
pub fn as_in_a_window<R>(f: impl FnOnce() -> R) -> R {
    rune::text::lend(&mut TextSystem::new(FONTS, FAMILIES), f)
}

/// Inter's x-height, used if a font's OS/2 table can't be read.
const FALLBACK_X_HEIGHT: f32 = 0.546;

/// The upright file of a bundled face; imported ones carry their x-height with them.
fn upright(face: Face) -> &'static [u8] {
    match face {
        Face::Imported(_) => &[],
        Face::Literata => LITERATA,
        Face::SourceSerif => SOURCE_SERIF,
        Face::Garamond => GARAMOND,
        Face::SourceSans => SOURCE_SANS,
        Face::Inter => INTER,
        Face::Atkinson => ATKINSON,
    }
}

/// x-height of a face as a fraction of its size.
pub fn x_height(face: Face) -> f32 {
    if let Face::Imported(f) = face {
        return f32::from(f.x_height_milli) / 1000.0;
    }
    read_x_height(upright(face)).unwrap_or(FALLBACK_X_HEIGHT)
}

/// Keeps a family name for the life of the process, once: Rune names families by `'static` text.
pub fn keep(name: String) -> &'static str {
    thread_local! {
        static KEPT: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    }
    KEPT.with_borrow_mut(|kept| {
        if let Some(known) = kept.iter().find(|k| **k == name) {
            return *known;
        }
        let name: &'static str = Box::leak(name.into_boxed_str());
        kept.push(name);
        name
    })
}

/// Registers a font file the reader imported and names it as a face (T11). `id` is how settings
/// remember it. None when it isn't a font Rune can read.
pub fn import_face(id: &str, bytes: &[u8]) -> Option<ImportedFace> {
    let family = rune::text::add_font(bytes.to_vec()).into_iter().next()?;
    let milli = (read_x_height(bytes).unwrap_or(FALLBACK_X_HEIGHT) * 1000.0).round();
    Some(ImportedFace {
        id: keep(id.to_owned()),
        family: keep(family),
        x_height_milli: (200..800).find(|&m| f32::from(m) >= milli).unwrap_or(500),
    })
}

/// Running text to average a character's width over (T5).
const SAMPLE: &str = "It was on a dreary night of November that I beheld the accomplishment of my \
    toils. With an anxiety that almost amounted to agony, I collected the instruments of life \
    around me, that I might infuse a spark of being into the lifeless thing that lay at my feet.";

/// The average width of a character of running text at `size`, spacing included.
pub fn char_width(t: &Typography, size: f32) -> f32 {
    thread_local! {
        static AVERAGE: RefCell<HashMap<(&'static str, u16), f32>> = RefCell::default();
    }
    // Widths scale with the size, so one measurement a face and weight is enough.
    let key = (t.face.family(), t.body_weight);
    let per_em = AVERAGE.with_borrow_mut(|known| {
        *known.entry(key).or_insert_with(|| {
            let style = TextStyle {
                family: Family::Named(key.0),
                ..TextStyle::new(20.0, f32::from(key.1))
            };
            let chars = SAMPLE.chars().count() as f32;
            measure(SAMPLE, &[], style, None).0 / chars / 20.0
        })
    });
    let words = SAMPLE.split(' ').count() as f32 / SAMPLE.chars().count() as f32;
    let spaces = (t.word_spacing_em - t.letter_spacing_em).max(0.0) * words;
    size * (per_em + t.letter_spacing_em + spaces)
}

/// `sxHeight / unitsPerEm` from an OpenType font (OS/2 version 2 or later).
fn read_x_height(font: &[u8]) -> Option<f32> {
    let units = f32::from(u16_at(table(font, *b"head")?, 18)?);
    let os2 = table(font, *b"OS/2")?;
    if u16_at(os2, 0)? < 2 || units == 0.0 {
        return None;
    }
    let x = f32::from(u16_at(os2, 86)?);
    (x > 0.0).then_some(x / units)
}

fn table(font: &[u8], tag: [u8; 4]) -> Option<&[u8]> {
    let count = usize::from(u16_at(font, 4)?);
    (0..count).find_map(|i| {
        let record = font.get(12 + 16 * i..28 + 16 * i)?;
        if record.get(..4)? != tag.as_slice() {
            return None;
        }
        let start = usize::try_from(u32_at(record, 8)?).ok()?;
        let len = usize::try_from(u32_at(record, 12)?).ok()?;
        font.get(start..start.checked_add(len)?)
    })
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes([*b.get(at)?, *b.get(at + 1)?]))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

#[cfg(test)]
mod tests {
    use folio_core::Face;
    use rune::Family;
    use rune::text::{measure, with_fonts};
    use rune::tok::TextStyle;

    use super::{FAMILIES, FONTS, read_x_height, upright, x_height};

    // DoD T3: x-heights come from the fonts themselves, so sizes can match them.
    #[test]
    fn every_face_has_a_readable_x_height() {
        for face in Face::ALL {
            let x = read_x_height(upright(face));
            assert!(
                x.is_some_and(|x| (0.38..0.6).contains(&x)),
                "{face:?}: {x:?}"
            );
        }
        assert!((x_height(Face::Inter) - 0.546).abs() < 0.001);
    }

    // DoD T3: every face is sized to the same on-screen x-height (within 5%).
    #[test]
    fn switching_face_keeps_the_x_height() {
        let mut s = crate::State::default();
        let mut heights = Vec::new();
        for face in Face::ALL {
            s.look.typography.face = face;
            heights.push(s.font_size() * x_height(face));
        }
        let lo = heights.iter().copied().fold(f32::MAX, f32::min);
        let hi = heights.iter().copied().fold(0.0, f32::max);
        assert!(hi / lo < 1.05, "{heights:?}");
    }

    // DoD T11: each face is registered under the family name the reader asks for. A wrong name
    // would fall back to the sans and measure exactly like Inter.
    #[test]
    fn every_face_resolves_to_its_own_font() {
        let _fonts = with_fonts(FONTS, FAMILIES);
        let width = |face: Face| {
            let style = TextStyle {
                family: Family::Named(face.family()),
                ..TextStyle::new(20.0, 400.0)
            };
            measure(
                "The quick brown fox jumps over the lazy dog",
                &[],
                style,
                None,
            )
            .0
        };
        let inter = width(Face::Inter);
        for face in Face::ALL.into_iter().filter(|&f| f != Face::Inter) {
            let w = width(face);
            assert!(
                (w - inter).abs() > inter * 0.01,
                "{face:?} measures like Inter ({w} vs {inter})"
            );
        }
    }
}
