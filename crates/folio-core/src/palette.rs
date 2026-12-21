//! Reading themes (DoD V1–V3). Every built-in palette keeps body text at 7:1 or better.

/// An sRGB colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    /// WCAG 2.x relative luminance.
    pub fn luminance(self) -> f32 {
        fn channel(c: u8) -> f32 {
            let c = f32::from(c) / 255.0;
            if c <= 0.040_45 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * channel(self.0) + 0.7152 * channel(self.1) + 0.0722 * channel(self.2)
    }

    /// WCAG 2.x contrast ratio between two colours, from 1.0 to 21.0.
    pub fn contrast(self, other: Self) -> f32 {
        let (a, b) = (self.luminance(), other.luminance());
        let (hi, lo) = if a > b { (a, b) } else { (b, a) };
        (hi + 0.05) / (lo + 0.05)
    }
}

/// Text and page colours for one theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub text: Rgb,
    pub page: Rgb,
}

impl Palette {
    /// Near-black on off-white: not pure #000 on #FFF.
    pub const LIGHT: Self = Self {
        text: Rgb(0x1A, 0x1A, 0x1A),
        page: Rgb(0xF7, 0xF5, 0xF0),
    };
    pub const SEPIA: Self = Self {
        text: Rgb(0x3A, 0x2E, 0x22),
        page: Rgb(0xF2, 0xE8, 0xD5),
    };
    /// Soft off-white on true black: the OLED panel is off behind the page.
    pub const DARK: Self = Self {
        text: Rgb(0xD9, 0xD4, 0xCC),
        page: Rgb(0x00, 0x00, 0x00),
    };
    /// Warm brownish text on true black, for reading at night: less blue, still 7:1.
    pub const NIGHT: Self = Self {
        text: Rgb(0xC8, 0xB2, 0x96),
        page: Rgb(0x00, 0x00, 0x00),
    };

    pub fn contrast(self) -> f32 {
        self.text.contrast(self.page)
    }
}

/// Which theme the reader picked. `System` follows Android's light/dark setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Sepia,
    Dark,
    Night,
}

impl ThemeMode {
    pub fn palette(self, system_dark: bool) -> Palette {
        match self {
            Self::System if system_dark => Palette::DARK,
            Self::System | Self::Light => Palette::LIGHT,
            Self::Sepia => Palette::SEPIA,
            Self::Dark => Palette::DARK,
            Self::Night => Palette::NIGHT,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Palette, Rgb, ThemeMode};

    #[test]
    fn contrast_matches_wcag_reference_values() {
        let white = Rgb(255, 255, 255);
        let black = Rgb(0, 0, 0);
        assert!((black.contrast(white) - 21.0).abs() < 0.01);
        assert!((white.contrast(white) - 1.0).abs() < 0.01);
    }

    #[test]
    fn every_built_in_palette_clears_aaa_contrast() {
        for (name, p) in [
            ("light", Palette::LIGHT),
            ("sepia", Palette::SEPIA),
            ("dark", Palette::DARK),
            ("night", Palette::NIGHT),
        ] {
            assert!(
                p.contrast() >= 7.0,
                "{name} is {:.2}:1, DoD V3 needs 7:1",
                p.contrast()
            );
        }
    }

    #[test]
    fn system_mode_follows_android() {
        assert_eq!(ThemeMode::System.palette(true), Palette::DARK);
        assert_eq!(ThemeMode::System.palette(false), Palette::LIGHT);
    }
}
