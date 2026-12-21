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
    /// UI chrome (menu headings, captions). At least 4.5:1 on `page`.
    pub muted: Rgb,
}

impl Palette {
    /// Dark/Night optical compensation (DoD V4): slightly larger, slightly heavier.
    pub const OLED_SIZE: f32 = 1.05;
    pub const OLED_WEIGHT: u16 = 440;
    pub const BODY_WEIGHT: u16 = 400;
    /// Lifted sheet over true black, so the menu separates from the OLED page.
    pub const OLED_SHEET: Rgb = Rgb(0x14, 0x14, 0x14);

    /// Near-black on off-white: not pure #000 on #FFF.
    pub const LIGHT: Self = Self {
        text: Rgb(0x1A, 0x1A, 0x1A),
        page: Rgb(0xF7, 0xF5, 0xF0),
        muted: Rgb(0x5C, 0x5A, 0x56),
    };
    pub const SEPIA: Self = Self {
        text: Rgb(0x3A, 0x2E, 0x22),
        page: Rgb(0xF2, 0xE8, 0xD5),
        muted: Rgb(0x6B, 0x58, 0x42),
    };
    /// Soft off-white on true black: the OLED panel is off behind the page.
    pub const DARK: Self = Self {
        text: Rgb(0xD9, 0xD4, 0xCC),
        page: Rgb(0x00, 0x00, 0x00),
        muted: Rgb(0x9E, 0x9A, 0x92),
    };
    /// Warm brownish text on true black, for reading at night: less blue, still 7:1.
    pub const NIGHT: Self = Self {
        text: Rgb(0xC8, 0xB2, 0x96),
        page: Rgb(0x00, 0x00, 0x00),
        muted: Rgb(0x9A, 0x88, 0x70),
    };

    pub fn contrast(self) -> f32 {
        self.text.contrast(self.page)
    }

    /// Contrast of muted UI ink against the page (WCAG AA needs 4.5:1).
    pub fn muted_contrast(self) -> f32 {
        self.muted.contrast(self.page)
    }

    /// True-black page: Dark, Night, and System-when-dark.
    pub fn oled(self) -> bool {
        self.page == Rgb(0, 0, 0)
    }

    /// Body size multiplier (DoD V4).
    pub fn size_scale(self) -> f32 {
        if self.oled() { Self::OLED_SIZE } else { 1.0 }
    }

    /// Body weight (DoD V4).
    pub fn body_weight(self) -> u16 {
        if self.oled() {
            Self::OLED_WEIGHT
        } else {
            Self::BODY_WEIGHT
        }
    }

    /// Fill for chrome that sits on the page: lifted off OLED black, otherwise the page itself.
    pub fn sheet(self) -> Rgb {
        if self.oled() {
            Self::OLED_SHEET
        } else {
            self.page
        }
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

    /// A short stable name, for keys and the prefs file.
    pub const fn id(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Sepia => "sepia",
            Self::Dark => "dark",
            Self::Night => "night",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "system" => Some(Self::System),
            "light" => Some(Self::Light),
            "sepia" => Some(Self::Sepia),
            "dark" => Some(Self::Dark),
            "night" => Some(Self::Night),
            _ => None,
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
            assert!(
                p.muted_contrast() >= 4.5,
                "{name} muted is {:.2}:1, WCAG AA needs 4.5:1",
                p.muted_contrast()
            );
        }
    }

    #[test]
    fn dark_and_night_are_one_size_step_larger_and_heavier() {
        // DoD V4
        assert!((Palette::DARK.size_scale() - 1.05).abs() < f32::EPSILON);
        assert_eq!(Palette::DARK.body_weight(), 440);
        assert_eq!(Palette::NIGHT.body_weight(), 440);
        assert!((Palette::LIGHT.size_scale() - 1.0).abs() < f32::EPSILON);
        assert_eq!(Palette::LIGHT.body_weight(), 400);
        assert_eq!(Palette::SEPIA.body_weight(), 400);
    }

    #[test]
    fn system_mode_follows_android() {
        assert_eq!(ThemeMode::System.palette(true), Palette::DARK);
        assert_eq!(ThemeMode::System.palette(false), Palette::LIGHT);
    }

    #[test]
    fn theme_ids_round_trip() {
        for mode in [
            ThemeMode::System,
            ThemeMode::Light,
            ThemeMode::Sepia,
            ThemeMode::Dark,
            ThemeMode::Night,
        ] {
            assert_eq!(ThemeMode::from_id(mode.id()), Some(mode));
        }
        assert_eq!(ThemeMode::from_id("nope"), None);
    }
}
