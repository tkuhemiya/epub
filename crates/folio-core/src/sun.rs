//! Sunrise and sunset from the date and a place, with no network and no location permission
//! (DoD V6, L9). The place is the city the phone's time zone is named after.

/// `zone latitude longitude` per line, from the public-domain tz database's `zone.tab`.
const ZONES: &str = include_str!("zones.txt");

/// Latitude and longitude of a time zone's city, by its name (`Asia/Colombo`).
#[must_use]
pub fn place_of(zone: &str) -> Option<(f32, f32)> {
    ZONES.lines().find_map(|line| {
        let mut parts = line.split(' ');
        if parts.next()? != zone {
            return None;
        }
        Some((parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
    })
}

/// Sunrise and sunset in minutes after local midnight, `offset` minutes east of UTC. None where
/// the sun doesn't rise or set that day. NOAA's short formula, good to a few minutes.
#[must_use]
pub fn rise_and_set(day: i64, lat: f32, lon: f32, offset: f32) -> Option<(f32, f32)> {
    // Days into a year of 365.2422; the epoch, 1970-01-01, is day zero.
    let year_day = (i32::try_from(day).ok()? as f32).rem_euclid(365.242_2);
    let g = std::f32::consts::TAU * year_day / 365.242_2;
    let equation = 229.18
        * (0.000_075 + 0.001_868 * g.cos()
            - 0.032_077 * g.sin()
            - 0.014_615 * (2.0 * g).cos()
            - 0.040_849 * (2.0 * g).sin());
    let declination = 0.006_918 - 0.399_912 * g.cos() + 0.070_257 * g.sin()
        - 0.006_758 * (2.0 * g).cos()
        + 0.000_907 * (2.0 * g).sin();
    let lat = lat.to_radians();
    // The sun's edge touches the horizon at 90.833 degrees from the zenith, refraction included.
    let cos_hour = 90.833_f32.to_radians().cos() / (lat.cos() * declination.cos())
        - lat.tan() * declination.tan();
    if !(-1.0..=1.0).contains(&cos_hour) {
        return None;
    }
    let half = 4.0 * cos_hour.acos().to_degrees();
    let noon = 720.0 - 4.0 * lon - equation + offset;
    Some((
        (noon - half).rem_euclid(1440.0),
        (noon + half).rem_euclid(1440.0),
    ))
}

#[cfg(test)]
mod tests {
    use super::{place_of, rise_and_set};

    fn near(got: f32, hour: f32, minute: f32) {
        let want = hour * 60.0 + minute;
        assert!((got - want).abs() < 6.0, "{got} is not near {want}");
    }

    // DoD V6: published times. London 2026-06-21 04:43–21:21 BST; Colombo 2026-12-21 06:19–18:00.
    #[test]
    fn sunset_matches_the_almanac() {
        let (rise, set) = rise_and_set(20_625, 51.5, -0.12, 60.0).unwrap();
        near(rise, 4.0, 43.0);
        near(set, 21.0, 21.0);
        let (lat, lon) = place_of("Asia/Colombo").unwrap();
        let (rise, set) = rise_and_set(20_808, lat, lon, 330.0).unwrap();
        near(rise, 6.0, 19.0);
        near(set, 18.0, 0.0);
    }

    #[test]
    fn the_midnight_sun_never_sets() {
        assert!(rise_and_set(20_625, 78.2, 15.6, 120.0).is_none());
        assert!(place_of("Nowhere/Atlantis").is_none());
    }
}
