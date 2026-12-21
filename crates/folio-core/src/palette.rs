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

impl Rgb {
    /// `RRGGBB`, for settings files and the colour fields.
    #[must_use]
    pub fn hex(self) -> String {
        format!("{:02X}{:02X}{:02X}", self.0, self.1, self.2)
    }

    /// Reads `RRGGBB` or `#RRGGBB`.
    #[must_use]
    pub fn from_hex(text: &str) -> Option<Self> {
        let hex = text.trim().trim_start_matches('#');
        if hex.len() != 6 || !hex.is_ascii() {
            return None;
        }
        let part = |i: usize| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok();
        Some(Self(part(0)?, part(2)?, part(4)?))
    }

    /// This colour moved `amount` of the way (0.0 to 1.0) towards another.
    #[must_use]
    pub fn mix(self, other: Self, amount: f32) -> Self {
        let step = |a: u8, b: u8| {
            let x = f32::from(a) + (f32::from(b) - f32::from(a)) * amount.clamp(0.0, 1.0);
            (0..=u8::MAX)
                .min_by(|p, q| {
                    (f32::from(*p) - x)
                        .abs()
                        .total_cmp(&(f32::from(*q) - x).abs())
                })
                .unwrap_or(a)
        };
        Self(
            step(self.0, other.0),
            step(self.1, other.1),
            step(self.2, other.2),
        )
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

    /// Below this, a custom theme warns that text is hard to read (V3).
    pub const LOW_CONTRAST: f32 = 4.5;

    /// A theme from the reader's own text and page colours (V2). Muted ink sits a quarter of the
    /// way towards the page, so it stays readable whenever the text is.
    #[must_use]
    pub fn custom(text: Rgb, page: Rgb) -> Self {
        Self {
            text,
            page,
            muted: text.mix(page, 0.25),
        }
    }

    /// True when body text is under 4.5:1 (V3).
    #[must_use]
    pub fn low_contrast(self) -> bool {
        self.contrast() < Self::LOW_CONTRAST
    }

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
    /// The reader's own colours (V2).
    Custom(Palette),
}

impl ThemeMode {
    pub fn palette(self, system_dark: bool) -> Palette {
        match self {
            Self::System if system_dark => Palette::DARK,
            Self::System | Self::Light => Palette::LIGHT,
            Self::Sepia => Palette::SEPIA,
            Self::Dark => Palette::DARK,
            Self::Night => Palette::NIGHT,
            Self::Custom(p) => p,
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
            Self::Custom(_) => "custom",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "system" => Some(Self::System),
            "light" => Some(Self::Light),
            "sepia" => Some(Self::Sepia),
            "dark" => Some(Self::Dark),
            "night" => Some(Self::Night),
            _ => None, // custom themes carry colours: see `settings`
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

    // DoD V2, V3
    #[test]
    fn a_custom_theme_warns_when_its_text_is_hard_to_read() {
        let good = Palette::custom(Rgb(0x20, 0x30, 0x20), Rgb(0xE8, 0xF0, 0xE0));
        assert!(!good.low_contrast());
        let bad = Palette::custom(Rgb(0x90, 0x90, 0x90), Rgb(0xC0, 0xC0, 0xC0));
        assert!(bad.low_contrast());
    }

    #[test]
    fn hex_colours_round_trip() {
        let c = Rgb(0x1A, 0xF0, 0x07);
        assert_eq!(Rgb::from_hex(&c.hex()), Some(c));
        assert_eq!(Rgb::from_hex("#1af007"), Some(c));
        assert_eq!(Rgb::from_hex("1af0"), None);
        assert_eq!(Rgb::from_hex("ééé"), None);
    }
}
