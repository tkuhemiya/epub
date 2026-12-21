//! Splits a chapter into screen pages (DoD N1, N3, T4, T5, T7, T9, T10, T14).
//!
//! Pagination is a pure function of the chapter, the page geometry and the reader's settings, so
//! the same position always lands on the same page: after a rotate-and-back, a reopen or a
//! theme change (N3). Measuring lines is behind [`Measure`]; the app passes Rune's text engine.

mod breaker;
mod filler;
mod hyphen;
mod paginate;
mod paragraph;
mod table;

pub use hyphen::English;
pub use paginate::{Item, ItemKind, Layout, Page, TextRun, paginate};
pub use paragraph::{Fragment, Line, Measure, Paragraph, tracked};

use folio_core::{Formatting, Typography};

/// The page area in logical points (dp on Android).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Geometry {
    pub width: f32,
    pub height: f32,
    /// Space reserved at the top and bottom (safe area, progress bar).
    pub inset_top: f32,
    pub inset_bottom: f32,
}

/// Everything pagination depends on. Equal settings give identical pages.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    pub geometry: Geometry,
    pub typography: Typography,
    /// Body font size in points, derived from the x-height target (T1).
    pub font_size: f32,
    /// The average width of a character of body text in points, which caps the column at
    /// [`Typography::max_cpl`] characters (T5). 0 leaves the column as wide as the page.
    pub char_width: f32,
    /// Whose formatting to use (T14).
    pub formatting: Formatting,
    /// One endless page, for continuous scroll (N1).
    pub scroll: bool,
    /// The dictionary for hyphens; None leaves words whole (T8).
    pub language: Option<English>,
}

impl Settings {
    /// Side margin in points: the larger of the configured fraction and 16 dp (T10), and wider
    /// still when lines would run past the most characters a line may hold (T5).
    pub fn side_margin(&self) -> f32 {
        (self.geometry.width - self.column_width()) / 2.0
    }

    /// Width of the text column.
    pub fn column_width(&self) -> f32 {
        let page = self.geometry.width;
        let margin = (page * self.typography.margin_fraction).max(16.0);
        let widest = if self.char_width > 0.0 {
            self.char_width * f32::from(self.typography.max_cpl)
        } else {
            f32::INFINITY
        };
        (page - 2.0 * margin).min(widest).max(1.0)
    }

    /// Height available for text on each page.
    pub fn column_height(&self) -> f32 {
        if self.scroll {
            f32::MAX / 4.0
        } else {
            self.screen_height()
        }
    }

    /// Height of the column on the screen, which bounds pictures even in continuous scroll.
    pub fn screen_height(&self) -> f32 {
        let g = self.geometry;
        (g.height - g.inset_top - g.inset_bottom).max(1.0)
    }

    /// Body line height in points (T4).
    pub fn line_height(&self) -> f32 {
        self.font_size * self.typography.line_height
    }
}

#[cfg(test)]
mod tests;
