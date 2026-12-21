//! Signs of trouble while reading (DoD R3): turns taken back, accidental turns, re-reading.

/// A back-turn this soon after a turn was probably undoing an accident.
pub const QUICK_BACK_MS: i64 = 2_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Friction {
    /// The last turn or jump was undone.
    Undo,
    /// A turn back within two seconds of a turn forward.
    QuickBack,
    /// Turning back more than one page to read something again.
    Reread,
    /// A word looked up.
    Lookup,
}

impl Friction {
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Undo => "undo",
            Self::QuickBack => "quick-back",
            Self::Reread => "reread",
            Self::Lookup => "lookup",
        }
    }

    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        [Self::Undo, Self::QuickBack, Self::Reread, Self::Lookup]
            .into_iter()
            .find(|f| f.id() == id)
    }
}

/// Watches page turns and says which ones were friction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TurnWatch {
    last_forward_ms: Option<i64>,
    /// Pages turned back in a row.
    back: u32,
}

impl TurnWatch {
    /// Records a turn at `now_ms` and returns what it was, if anything. A run back is one
    /// re-read, counted when it passes its first page.
    pub fn turned(&mut self, forward: bool, now_ms: i64) -> Option<Friction> {
        if forward {
            self.last_forward_ms = Some(now_ms);
            self.back = 0;
            return None;
        }
        self.back += 1;
        let quick = self
            .last_forward_ms
            .take()
            .is_some_and(|t| now_ms - t <= QUICK_BACK_MS);
        if quick && self.back == 1 {
            Some(Friction::QuickBack)
        } else if self.back == 2 {
            Some(Friction::Reread)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Friction, TurnWatch};

    // DoD R3
    #[test]
    fn quick_backs_and_rereads_are_counted_once_each() {
        let mut w = TurnWatch::default();
        assert_eq!(w.turned(true, 0), None);
        assert_eq!(w.turned(false, 1_500), Some(Friction::QuickBack));
        assert_eq!(w.turned(true, 10_000), None);
        assert_eq!(
            w.turned(false, 40_000),
            None,
            "one page back is not a re-read"
        );
        assert_eq!(w.turned(false, 41_000), Some(Friction::Reread));
        assert_eq!(w.turned(false, 42_000), None, "the same run back");
    }

    #[test]
    fn ids_round_trip() {
        for f in [
            Friction::Undo,
            Friction::QuickBack,
            Friction::Reread,
            Friction::Lookup,
        ] {
            assert_eq!(Friction::from_id(f.id()), Some(f));
        }
    }
}
