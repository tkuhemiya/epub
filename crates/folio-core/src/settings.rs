//! Everything the reader can adjust, and its text form for the settings files. One `key=value`
//! a line; a key this version doesn't know, or a value out of range, falls back to the default.

use crate::light::{Light, Schedule};
use crate::palette::{Palette, Rgb, ThemeMode};
use crate::typography::{Align, Face, ParagraphStyle, Typography};

/// Whose formatting a book is shown in (DoD T14, L3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Formatting {
    /// The reader's type for body text, the book's structure around it.
    #[default]
    Mine,
    /// The book's own sizes, alignment, spacing and fonts.
    Publisher,
    /// None of the book's CSS: for books whose styling breaks the page.
    Plain,
}

impl Formatting {
    pub const ALL: [Self; 3] = [Self::Mine, Self::Publisher, Self::Plain];

    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Mine => "mine",
            Self::Publisher => "publisher",
            Self::Plain => "plain",
        }
    }
}

/// How a book looks. Each book keeps its own; new books start from the default.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Look {
    pub theme: ThemeMode,
    pub typography: Typography,
    /// Continuous scroll instead of pages (N1).
    pub scroll: bool,
    pub formatting: Formatting,
}

/// How the screen may turn (I5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Orientation {
    #[default]
    Free,
    Portrait,
    Landscape,
}

impl Orientation {
    pub const ALL: [Self; 3] = [Self::Free, Self::Portrait, Self::Landscape];

    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Free => "free",
            Self::Portrait => "portrait",
            Self::Landscape => "landscape",
        }
    }
}

/// Touch and keys (I1, I2, I5).
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent switches, each set by the reader"
)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Controls {
    /// How much of the page's width turns it, on each side.
    pub side_share: f32,
    /// Back on the right, for the left hand.
    pub mirrored: bool,
    pub volume_keys: bool,
    /// Volume up goes forward instead of back.
    pub volume_inverted: bool,
    pub orientation: Orientation,
    /// The thin progress line (N5).
    pub show_progress: bool,
}

impl Controls {
    /// At the widest, a fifth of the page is left in the middle for the menu.
    pub const SIDE_RANGE: (f32, f32) = (0.15, 0.4);
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            side_share: 0.3,
            mirrored: false,
            volume_keys: true,
            volume_inverted: false,
            orientation: Orientation::Free,
            show_progress: true,
        }
    }
}

/// Silencing notifications while reading (A2, A3).
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent switches, each set by the reader"
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quiet {
    /// Silent for this reading session.
    pub on: bool,
    /// Turn it on by itself whenever a book opens.
    pub always: bool,
    /// Starred contacts may still call and message.
    pub starred: bool,
    pub alarms: bool,
}

impl Default for Quiet {
    fn default() -> Self {
        Self {
            on: false,
            always: false,
            starred: true,
            alarms: true,
        }
    }
}

/// Settings shared by every book.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Settings {
    /// What a book starts from until it has its own look.
    pub look: Look,
    pub light: Light,
    pub controls: Controls,
    pub quiet: Quiet,
    /// Fixed chart thresholds instead of your own quartiles (P2).
    pub fixed_shades: bool,
}

fn flag(on: bool) -> &'static str {
    if on { "yes" } else { "no" }
}

fn as_flag(v: &str) -> Option<bool> {
    match v {
        "yes" => Some(true),
        "no" => Some(false),
        _ => None,
    }
}

fn number(v: &str, (lo, hi): (f32, f32)) -> Option<f32> {
    let n: f32 = v.parse().ok()?;
    n.is_finite().then(|| n.clamp(lo, hi))
}

fn theme_text(theme: ThemeMode) -> String {
    match theme {
        ThemeMode::Custom(p) => format!("custom {} {}", p.text.hex(), p.page.hex()),
        named => named.id().to_owned(),
    }
}

fn theme_from(v: &str) -> Option<ThemeMode> {
    let Some(colours) = v.strip_prefix("custom ") else {
        return ThemeMode::from_id(v);
    };
    let (text, page) = colours.split_once(' ')?;
    Some(ThemeMode::Custom(Palette::custom(
        Rgb::from_hex(text)?,
        Rgb::from_hex(page)?,
    )))
}

impl Look {
    /// The look as `key=value` pairs, for its file and the reading log (R2).
    #[must_use]
    pub fn pairs(&self) -> Vec<(&'static str, String)> {
        let t = &self.typography;
        let paragraph = match t.paragraph {
            ParagraphStyle::Indent(em) => format!("indent {em}"),
            ParagraphStyle::Spaced(lines) => format!("spaced {lines}"),
        };
        vec![
            ("theme", theme_text(self.theme)),
            ("face", t.face.id().to_owned()),
            ("size", format!("{:.2}", t.scale())),
            ("line-height", format!("{:.2}", t.line_height)),
            ("margin", format!("{:.2}", t.margin_fraction)),
            ("letter-spacing", format!("{:.3}", t.letter_spacing_em)),
            ("word-spacing", format!("{:.3}", t.word_spacing_em)),
            ("justified", flag(t.align == Align::Justify).to_owned()),
            ("paragraph", paragraph),
            ("bionic", flag(t.bionic).to_owned()),
            ("scroll", flag(self.scroll).to_owned()),
            ("formatting", self.formatting.id().to_owned()),
        ]
    }

    fn set(&mut self, key: &str, v: &str, face: &dyn Fn(&str) -> Option<Face>) -> Option<()> {
        let t = self.typography;
        match key {
            "theme" => self.theme = theme_from(v)?,
            "face" => self.typography.face = Face::from_id(v).or_else(|| face(v))?,
            "size" => self.typography = t.with_scale(number(v, Typography::SCALE_RANGE)?),
            "line-height" => {
                self.typography = t.with_line_height(number(v, Typography::LINE_HEIGHT_RANGE)?);
            }
            "margin" => self.typography = t.with_margin(number(v, Typography::MARGIN_RANGE)?),
            "letter-spacing" => {
                self.typography =
                    t.with_letter_spacing(number(v, Typography::LETTER_SPACING_RANGE)?);
            }
            "word-spacing" => {
                self.typography = t.with_word_spacing(number(v, Typography::WORD_SPACING_RANGE)?);
            }
            "justified" => {
                self.typography.align = if as_flag(v)? {
                    Align::Justify
                } else {
                    Align::Left
                };
            }
            "paragraph" => {
                let (kind, amount) = v.split_once(' ')?;
                self.typography.paragraph = match kind {
                    "indent" => ParagraphStyle::Indent(number(amount, (0.5, 3.0))?),
                    "spaced" => ParagraphStyle::Spaced(number(amount, (0.25, 2.0))?),
                    _ => return None,
                };
            }
            "bionic" => self.typography.bionic = as_flag(v)?,
            "scroll" => self.scroll = as_flag(v)?,
            "formatting" => {
                self.formatting = Formatting::ALL.into_iter().find(|f| f.id() == v)?;
            }
            _ => return None,
        }
        Some(())
    }

    #[must_use]
    pub fn to_text(&self) -> String {
        lines(&self.pairs())
    }

    /// Reads a look written by [`Look::to_text`], starting from `base`. `face` finds imported
    /// fonts by id.
    #[must_use]
    pub fn from_text(text: &str, base: Self, face: &dyn Fn(&str) -> Option<Face>) -> Self {
        let mut look = base;
        for (key, value) in entries(text) {
            // An unknown key or a bad value keeps what `base` had.
            let _known = look.set(key, value, face);
        }
        look
    }
}

fn lines(pairs: &[(&'static str, String)]) -> String {
    let mut out = String::new();
    for (key, value) in pairs {
        for part in [key, "=", value, "\n"] {
            out.push_str(part);
        }
    }
    out
}

fn entries(text: &str) -> impl Iterator<Item = (&str, &str)> {
    text.lines()
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.trim(), v.trim()))
}

fn schedule_text(s: Schedule) -> String {
    match s {
        Schedule::Off => "off".to_owned(),
        Schedule::Between { on, off } => format!("between {on} {off}"),
        Schedule::Sun { lat, lon } => format!("sun {lat} {lon}"),
    }
}

fn schedule_from(v: &str) -> Option<Schedule> {
    let mut parts = v.split(' ');
    let kind = parts.next()?;
    let mut next = || parts.next();
    match kind {
        "off" => Some(Schedule::Off),
        "between" => Some(Schedule::Between {
            on: next()?.parse::<u16>().ok()? % 1440,
            off: next()?.parse::<u16>().ok()? % 1440,
        }),
        "sun" => Some(Schedule::Sun {
            lat: number(next()?, (-90.0, 90.0))?,
            lon: number(next()?, (-180.0, 180.0))?,
        }),
        _ => None,
    }
}

impl Settings {
    #[must_use]
    pub fn to_text(&self) -> String {
        let (l, c, q) = (&self.light, &self.controls, &self.quiet);
        let mut pairs = self.look.pairs();
        pairs.extend([
            ("warm", flag(l.warm).to_owned()),
            ("warmth", format!("{:.2}", l.warmth)),
            (
                "brightness",
                l.brightness
                    .map_or("phone".to_owned(), |b| format!("{b:.2}")),
            ),
            ("bedtime", flag(l.bedtime).to_owned()),
            ("schedule", schedule_text(l.schedule)),
            ("side-share", format!("{:.2}", c.side_share)),
            ("mirrored", flag(c.mirrored).to_owned()),
            ("volume-keys", flag(c.volume_keys).to_owned()),
            ("volume-inverted", flag(c.volume_inverted).to_owned()),
            ("orientation", c.orientation.id().to_owned()),
            ("show-progress", flag(c.show_progress).to_owned()),
            ("quiet-always", flag(q.always).to_owned()),
            ("quiet-starred", flag(q.starred).to_owned()),
            ("quiet-alarms", flag(q.alarms).to_owned()),
            ("fixed-shades", flag(self.fixed_shades).to_owned()),
        ]);
        lines(&pairs)
    }

    /// Reads settings written by [`Settings::to_text`], or the `theme face` line older versions
    /// wrote.
    #[must_use]
    pub fn from_text(text: &str, face: &dyn Fn(&str) -> Option<Face>) -> Self {
        let mut s = Self::default();
        if !text.contains('=') {
            let mut words = text.split_whitespace();
            for key in ["theme", "face"] {
                let _known = words.next().and_then(|v| s.look.set(key, v, face));
            }
            return s;
        }
        for (key, value) in entries(text) {
            if s.look.set(key, value, face).is_none() {
                let _known = s.set(key, value);
            }
        }
        s
    }

    fn set(&mut self, key: &str, v: &str) -> Option<()> {
        let unit = (0.0, 1.0);
        let (l, c, q) = (&mut self.light, &mut self.controls, &mut self.quiet);
        match key {
            "warm" => l.warm = as_flag(v)?,
            "warmth" => l.warmth = number(v, unit)?,
            "brightness" => l.brightness = number(v, unit),
            "bedtime" => l.bedtime = as_flag(v)?,
            "schedule" => l.schedule = schedule_from(v)?,
            "side-share" => c.side_share = number(v, Controls::SIDE_RANGE)?,
            "mirrored" => c.mirrored = as_flag(v)?,
            "volume-keys" => c.volume_keys = as_flag(v)?,
            "volume-inverted" => c.volume_inverted = as_flag(v)?,
            "orientation" => {
                c.orientation = Orientation::ALL.into_iter().find(|o| o.id() == v)?;
            }
            "show-progress" => c.show_progress = as_flag(v)?,
            "quiet-always" => q.always = as_flag(v)?,
            "quiet-starred" => q.starred = as_flag(v)?,
            "quiet-alarms" => q.alarms = as_flag(v)?,
            "fixed-shades" => self.fixed_shades = as_flag(v)?,
            _ => return None,
        }
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::{Controls, Formatting, Look, Orientation, Settings};
    use crate::light::{Light, Schedule};
    use crate::palette::{Palette, Rgb, ThemeMode};
    use crate::typography::{Align, Face, ParagraphStyle, Typography};

    fn changed() -> Settings {
        Settings {
            look: Look {
                theme: ThemeMode::Custom(Palette::custom(Rgb(1, 2, 3), Rgb(250, 240, 230))),
                typography: Typography {
                    face: Face::Garamond,
                    align: Align::Justify,
                    paragraph: ParagraphStyle::Spaced(0.5),
                    bionic: true,
                    ..Typography::default()
                }
                .with_scale(1.4)
                .with_line_height(1.8)
                .with_letter_spacing(0.1)
                .with_word_spacing(0.2)
                .with_margin(0.1),
                scroll: true,
                formatting: Formatting::Plain,
            },
            light: Light {
                warm: true,
                warmth: 0.75,
                brightness: Some(0.1),
                bedtime: true,
                schedule: Schedule::Between { on: 1290, off: 390 },
            },
            controls: Controls {
                side_share: 0.4,
                mirrored: true,
                volume_keys: false,
                volume_inverted: true,
                orientation: Orientation::Landscape,
                show_progress: false,
            },
            fixed_shades: true,
            ..Settings::default()
        }
    }

    // DoD N1, I5: every adjustment persists.
    #[test]
    fn settings_round_trip() {
        for s in [Settings::default(), changed()] {
            assert_eq!(
                Settings::from_text(&s.to_text(), &|_| None).to_text(),
                s.to_text()
            );
        }
        let back = Settings::from_text(&changed().to_text(), &|_| None);
        assert_eq!(back.look.theme, changed().look.theme);
        assert_eq!(back.light, changed().light);
        assert_eq!(back.controls, changed().controls);
    }

    #[test]
    fn older_files_and_nonsense_still_load() {
        let old = Settings::from_text("night garamond\n", &|_| None);
        assert_eq!(old.look.theme, ThemeMode::Night);
        assert_eq!(old.look.typography.face, Face::Garamond);
        let odd = Settings::from_text("size=9000\nline-height=x\nfuture=1\n", &|_| None);
        assert!((odd.look.typography.scale() - 3.0).abs() < 1e-3);
        assert!((odd.look.typography.line_height - 1.45).abs() < 1e-3);
    }

    #[test]
    fn a_book_keeps_its_own_look_over_the_default() {
        let look = Look::from_text("scroll=yes\n", changed().look, &|_| None);
        assert!(look.scroll);
        assert_eq!(look.theme, changed().look.theme);
    }
}
