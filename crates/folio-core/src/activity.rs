//! The reading log's arithmetic: active time (DoD P4) and the GitHub-style chart's shades (P1, P2).

/// Seconds that count as reading: each page's dwell time, capped so an open book left alone
/// doesn't inflate the chart.
pub fn active_seconds(page_dwell_secs: &[u32], cap_per_page_secs: u32) -> u64 {
    page_dwell_secs
        .iter()
        .map(|&s| u64::from(s.min(cap_per_page_secs)))
        .sum()
}

/// One square's colour on the activity chart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Shade {
    None,
    Low,
    Medium,
    High,
    Top,
}

/// Minute thresholds between shades: up to `bounds[0]` is Low, up to `bounds[1]` Medium,
/// up to `bounds[2]` High, above that Top.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShadeScale {
    bounds: [u32; 3],
}

impl ShadeScale {
    /// Used until there's enough history to adapt.
    pub const FIXED: Self = Self {
        bounds: [15, 30, 60],
    };
    const MIN_ACTIVE_DAYS: usize = 8;

    /// Quartiles of your active days, so the darkest square means a big day for you (P2).
    pub fn from_history(minutes_per_day: &[u32]) -> Self {
        let mut active: Vec<u32> = minutes_per_day.iter().copied().filter(|&m| m > 0).collect();
        if active.len() < Self::MIN_ACTIVE_DAYS {
            return Self::FIXED;
        }
        active.sort_unstable();
        let q = |num: usize| active[(active.len() * num).div_ceil(4).saturating_sub(1)];
        let (q1, q2, q3) = (q(1), q(2), q(3));
        Self {
            bounds: [q1, q2.max(q1 + 1), q3.max(q2.max(q1 + 1) + 1)],
        }
    }

    pub fn shade(&self, minutes: u32) -> Shade {
        match minutes {
            0 => Shade::None,
            m if m <= self.bounds[0] => Shade::Low,
            m if m <= self.bounds[1] => Shade::Medium,
            m if m <= self.bounds[2] => Shade::High,
            _ => Shade::Top,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Shade, ShadeScale, active_seconds};

    #[test]
    fn a_page_left_open_counts_three_minutes_at_most() {
        assert_eq!(active_seconds(&[40, 1200, 55], 180), 40 + 180 + 55);
    }

    #[test]
    fn short_history_uses_fixed_thresholds() {
        assert_eq!(ShadeScale::from_history(&[10, 20, 0, 0]), ShadeScale::FIXED);
    }

    #[test]
    fn shades_adapt_to_your_own_quartiles() {
        let days = [5, 10, 15, 20, 25, 30, 35, 40, 0, 0, 0];
        let scale = ShadeScale::from_history(&days);
        assert_eq!(scale.shade(0), Shade::None);
        assert_eq!(scale.shade(10), Shade::Low);
        assert_eq!(scale.shade(20), Shade::Medium);
        assert_eq!(scale.shade(30), Shade::High);
        assert_eq!(scale.shade(90), Shade::Top);
    }

    #[test]
    fn identical_days_still_give_ordered_thresholds() {
        let scale = ShadeScale::from_history(&[30; 12]);
        assert!(scale.shade(30) < scale.shade(31));
        assert!(scale.shade(31) < scale.shade(32));
    }
}
