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
