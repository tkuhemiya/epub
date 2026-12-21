//! Converting folio-core's palette and type settings into Rune values.

use folio_core::Rgb;
use rune::Color;
use rune::tok::TextStyle;

pub const HEADLINE: TextStyle = TextStyle::new(30.0, 600.0);
/// Line height is in points in Rune (not a multiplier).
pub const BODY: TextStyle = TextStyle::new(18.0, 400.0).lh(18.0 * 1.45);
pub const CAPTION: TextStyle = TextStyle::new(13.0, 400.0);
/// Tabular figures, so chapter counters and stats don't jump while scrubbing.
pub const TABULAR: TextStyle = CAPTION.features("'tnum' 1");
pub const STAT: TextStyle = TextStyle::new(24.0, 600.0).features("'tnum' 1");

pub fn color(c: Rgb) -> Color {
    Color::srgb_u8(c.0, c.1, c.2)
}

/// A channel from 0.0 to 1.0 as a byte.
pub fn channel(v: f32) -> u8 {
    let goal = v.clamp(0.0, 1.0) * 255.0 - 0.5;
    (0..=u8::MAX)
        .find(|&b| f32::from(b) >= goal)
        .unwrap_or(u8::MAX)
}

/// The colour that multiplies each channel by `m`.
pub fn multiplier([r, g, b]: [f32; 3]) -> Color {
    Color::srgb_u8(channel(r), channel(g), channel(b))
}
