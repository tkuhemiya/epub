//! A position in a book that survives font, size and theme changes (DoD N3, N4, H2).

/// Where the reader is: which spine item, and how far through it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Locator {
    pub spine_index: u32,
    /// 0.0 at the start of the spine item, 1.0 at its end.
    pub progression: f32,
}

impl Locator {
    pub const START: Self = Self {
        spine_index: 0,
        progression: 0.0,
    };

    /// Builds a locator, clamping progression into 0.0..=1.0.
    pub fn new(spine_index: u32, progression: f32) -> Self {
        let progression = if progression.is_nan() {
            0.0
        } else {
            progression.clamp(0.0, 1.0)
        };
        Self {
            spine_index,
            progression,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Locator;

    #[test]
    fn progression_is_clamped_and_nan_becomes_the_start() {
        assert_eq!(Locator::new(2, 1.7).progression, 1.0);
        assert_eq!(Locator::new(2, -0.3).progression, 0.0);
        assert_eq!(Locator::new(2, f32::NAN).progression, 0.0);
    }
}
