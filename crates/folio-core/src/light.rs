//! Light: the warmth filter, dimming, bedtime mode and their schedule (DoD V5–V8).
//!
//! The filter is one multiply over everything the app draws, so it warms and dims the page, the
//! menus and the pictures alike, and leaves black black.

use crate::sun;

/// The warmest the filter goes (V5).
pub const WARMEST_KELVIN: f32 = 2700.0;
/// A screen's own white, near enough.
const NEUTRAL_KELVIN: f32 = 6500.0;
/// The filter fades in and out over this many minutes (V6).
pub const FADE_MINUTES: f32 = 15.0;
/// Below this the backlight is at its lowest and the page darkens instead (V7).
pub const BACKLIGHT_FLOOR: f32 = 0.2;
/// How dark the page itself goes at the bottom of the brightness range.
const DARKEST_PAGE: f32 = 0.3;
/// Bedtime's page multiplier: about 21% of the light, under the 30% V8 asks for.
const BEDTIME_DIM: f32 = 0.5;

const DAY_MINUTES: f32 = 1440.0;

/// When the filter comes on by itself (V6). Times are minutes after local midnight.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Schedule {
    #[default]
    Off,
    Between {
        on: u16,
        off: u16,
    },
    /// Sunset to sunrise at a place, worked out on the phone.
    Sun {
        lat: f32,
        lon: f32,
    },
}

/// The clock the schedule reads.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Clock {
    /// Local days since 1970-01-01.
    pub day: i64,
    /// Minutes after local midnight.
    pub minute: f32,
    /// Minutes east of UTC.
    pub offset: f32,
}

impl Clock {
    #[must_use]
    pub fn at(unix_secs: i64, offset_secs: i32) -> Self {
        let local = unix_secs + i64::from(offset_secs);
        let secs = u32::try_from(local.rem_euclid(86_400)).unwrap_or(0);
        Self {
            day: local.div_euclid(86_400),
            minute: secs as f32 / 60.0,
            offset: offset_secs as f32 / 60.0,
        }
    }
}

impl Schedule {
    /// When the filter turns on and off that day, in minutes after midnight.
    fn times(self, clock: Clock) -> Option<(f32, f32)> {
        match self {
            Self::Off => None,
            Self::Between { on, off } => (on != off).then(|| (f32::from(on), f32::from(off))),
            Self::Sun { lat, lon } => {
                let (rise, set) = sun::rise_and_set(clock.day, lat, lon, clock.offset)?;
                Some((set, rise))
            }
        }
    }

    /// How far on the filter is, 0.0 to 1.0: it fades in from the start time and is gone by the
    /// end time.
    #[must_use]
    pub fn strength(self, clock: Clock) -> f32 {
        let Some((on, off)) = self.times(clock) else {
            return 0.0;
        };
        let since = (clock.minute - on).rem_euclid(DAY_MINUTES);
        let length = (off - on).rem_euclid(DAY_MINUTES);
        if since >= length {
            return 0.0;
        }
        let rise = since / FADE_MINUTES;
        let fall = (length - since) / FADE_MINUTES;
        rise.min(fall).clamp(0.0, 1.0)
    }

    /// Seconds until the filter next looks different: a step of a fade, or its start. None when
    /// nothing is scheduled, so an idle page isn't woken (Q1).
    #[must_use]
    pub fn next_change(self, clock: Clock) -> Option<f32> {
        const STEP: f32 = 0.5;
        let (on, off) = self.times(clock)?;
        let since = (clock.minute - on).rem_euclid(DAY_MINUTES);
        let length = (off - on).rem_euclid(DAY_MINUTES);
        let minutes = if since >= length {
            DAY_MINUTES - since + STEP
        } else if since < FADE_MINUTES || length - since <= FADE_MINUTES {
            STEP
        } else {
            length - FADE_MINUTES - since + STEP
        };
        Some(minutes * 60.0)
    }
}

/// The light settings, shared by every book.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Light {
    /// Whether the warmth filter is on now, whatever the schedule says.
    pub warm: bool,
    /// How warm it is when on: 0.0 off to 1.0 at 2700 K.
    pub warmth: f32,
    /// In-app brightness, 0.0 to 1.0. None follows the phone.
    pub brightness: Option<f32>,
    pub bedtime: bool,
    pub schedule: Schedule,
}

impl Default for Light {
    fn default() -> Self {
        Self {
            warm: false,
            warmth: 0.6,
            brightness: None,
            bedtime: false,
            schedule: Schedule::Off,
        }
    }
}

impl Light {
    /// The filter's strength now, 0.0 to 1.0.
    #[must_use]
    pub fn warmth_now(&self, clock: Clock) -> f32 {
        if self.bedtime {
            return 1.0;
        }
        let share = if self.warm {
            1.0
        } else {
            self.schedule.strength(clock)
        };
        (self.warmth * share).clamp(0.0, 1.0)
    }

    /// The page multiplier from brightness and bedtime, 1.0 untouched.
    #[must_use]
    pub fn dim(&self) -> f32 {
        let below = self.brightness.map_or(1.0, |b| {
            let share = (b / BACKLIGHT_FLOOR).clamp(0.0, 1.0);
            DARKEST_PAGE + (1.0 - DARKEST_PAGE) * share
        });
        below * if self.bedtime { BEDTIME_DIM } else { 1.0 }
    }

    /// The backlight to ask Android for, 0.0 to 1.0, or None to leave it to the phone (V7).
    #[must_use]
    pub fn backlight(&self) -> Option<f32> {
        self.brightness
            .map(|b| ((b - BACKLIGHT_FLOOR) / (1.0 - BACKLIGHT_FLOOR)).clamp(0.0, 1.0))
    }

    /// What every pixel is multiplied by, red, green, blue.
    #[must_use]
    pub fn filter(&self, clock: Clock) -> [f32; 3] {
        let dim = self.dim();
        white_point(kelvin(self.warmth_now(clock))).map(|c| c * dim)
    }
}

/// The colour temperature of a warmth from 0.0 to 1.0.
#[must_use]
pub fn kelvin(warmth: f32) -> f32 {
    NEUTRAL_KELVIN - (NEUTRAL_KELVIN - WARMEST_KELVIN) * warmth.clamp(0.0, 1.0)
}

/// The sRGB of a black body, relative to a 6500 K white (Tanner Helland's fit).
fn white_point(kelvin: f32) -> [f32; 3] {
    fn raw(kelvin: f32) -> [f32; 3] {
        let t = kelvin / 100.0;
        let green = 99.470_8 * t.ln() - 161.119_57;
        let blue = 138.517_73 * (t - 10.0).ln() - 305.044_8;
        [1.0, green / 255.0, blue / 255.0]
    }
    let (at, white) = (raw(kelvin), raw(NEUTRAL_KELVIN));
    [
        1.0,
        (at[1] / white[1]).clamp(0.0, 1.0),
        (at[2] / white[2]).clamp(0.0, 1.0),
    ]
}

#[cfg(test)]
mod tests {
    use super::{Clock, Light, Schedule, kelvin};

    fn at(minute: f32) -> Clock {
        Clock {
            day: 20_000,
            minute,
            offset: 0.0,
        }
    }

    // DoD V5: off is untouched, the far end is 2700 K, and blue falls all the way.
    #[test]
    fn blue_drops_as_warmth_rises() {
        assert!((kelvin(1.0) - 2700.0).abs() < 1.0);
        let light = |warmth| Light {
            warm: true,
            warmth,
            ..Light::default()
        };
        assert_eq!(light(0.0).filter(at(0.0)), [1.0; 3]);
        let blues: Vec<f32> = [0.0, 0.25, 0.5, 0.75, 1.0]
            .map(|w| light(w).filter(at(0.0))[2])
            .to_vec();
        assert!(blues.windows(2).all(|w| w[1] < w[0]), "{blues:?}");
        assert!(blues[4] < 0.4);
    }

    // DoD V6: on at the set time, fading in over 15 minutes, off by the end time, across midnight.
    #[test]
    fn the_schedule_fades_in_and_is_off_on_time() {
        let s = Schedule::Between { on: 1290, off: 390 };
        assert!(s.strength(at(1289.0)).abs() < 1e-6);
        assert!((s.strength(at(1297.5)) - 0.5).abs() < 0.01);
        assert!((s.strength(at(1310.0)) - 1.0).abs() < 1e-6);
        assert!((s.strength(at(30.0)) - 1.0).abs() < 1e-6);
        assert!(s.strength(at(390.0)).abs() < 1e-6);
        assert!(Schedule::Off.strength(at(0.0)).abs() < 1e-6);
    }

    // DoD V6, Q1: woken at the start of a fade and during it, otherwise left alone.
    #[test]
    fn it_wakes_only_to_fade() {
        let s = Schedule::Between { on: 1200, off: 400 };
        assert_eq!(s.next_change(at(1199.0)), Some(90.0));
        assert_eq!(s.next_change(at(1205.0)), Some(30.0));
        assert!(s.next_change(at(0.0)).is_some_and(|secs| secs > 3600.0));
        assert_eq!(Schedule::Off.next_change(at(0.0)), None);
    }

    // DoD V7: the bottom of the range is darker than the lowest backlight alone.
    #[test]
    fn brightness_goes_below_the_backlight() {
        let at_level = |b| Light {
            brightness: Some(b),
            ..Light::default()
        };
        assert_eq!(at_level(0.2).backlight(), Some(0.0));
        assert!((at_level(0.2).dim() - 1.0).abs() < 1e-6);
        assert_eq!(at_level(0.0).backlight(), Some(0.0));
        assert!(at_level(0.0).dim() < 0.35);
        assert_eq!(at_level(1.0).backlight(), Some(1.0));
        assert_eq!(Light::default().backlight(), None);
    }

    // DoD V8: bedtime gives at most 30% of the light, and is fully warm.
    #[test]
    fn bedtime_is_under_a_third_of_the_light() {
        let day = Light::default();
        let night = Light {
            bedtime: true,
            ..day
        };
        let luminance = |l: Light| {
            let [r, g, b] = l.filter(at(0.0)).map(|c| c.powf(2.2));
            0.2126 * r + 0.7152 * g + 0.0722 * b
        };
        assert!(luminance(night) <= 0.3 * luminance(day));
        assert!((night.warmth_now(at(720.0)) - 1.0).abs() < 1e-6);
    }
}
