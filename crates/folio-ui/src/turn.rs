//! Page turns: which way a tap or swipe goes (DoD I1) and how a whole page arrives and leaves
//! (N2). Pages move as one sheet, never line by line, and the old and new text never overlap.

use rune::{Effect, Spring, SpringPair, Transition, Vec2};

use crate::Turn;

/// A swipe shorter than this, in points, is a tap.
pub const SWIPE_MIN: f32 = 40.0;

/// How far a page travels while it fades, in points. Short: the eye reads a hint of direction,
/// not a slide across the screen. OLED black (Dark, Night) uses 0: a fade with no slide, so
/// the panel doesn't smear (DoD V2).
const SHIFT: f32 = 18.0;

/// Under 150 ms all told (N2). The leaving page is gone before the new one shows, so the two
/// never read on top of each other.
const ARRIVE: Spring = Spring::new(0.14, 0.0);
const LEAVE: Spring = Spring::new(0.09, 0.0);

/// The last page turn: which way, and along which axis it was asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageMove {
    pub turn: Turn,
    /// A vertical swipe moves pages up and down; taps and sideways swipes move them across.
    pub vertical: bool,
}

impl Default for PageMove {
    fn default() -> Self {
        PageMove {
            turn: Turn::Forward,
            vertical: false,
        }
    }
}

/// The turn a finished swipe asks for, by its longer axis: left or up goes forward, right or
/// down goes back. `None` when it is too short to be a swipe.
#[must_use]
pub fn swipe(dx: f32, dy: f32) -> Option<PageMove> {
    if dx.hypot(dy) < SWIPE_MIN {
        return None;
    }
    let vertical = dy.abs() > dx.abs();
    let forward = if vertical { dy < 0.0 } else { dx < 0.0 };
    let turn = if forward { Turn::Forward } else { Turn::Back };
    Some(PageMove { turn, vertical })
}

/// Where the page a move brings in starts from, or where the page it removes goes to.
fn shift(m: PageMove, toward_reader: bool, distance: f32) -> Vec2 {
    let ahead = if m.turn == Turn::Forward {
        distance
    } else {
        -distance
    };
    let d = if toward_reader { ahead } else { -ahead };
    if m.vertical {
        Vec2::new(0.0, d)
    } else {
        Vec2::new(d, 0.0)
    }
}

fn distance(oled: bool) -> f32 {
    if oled { 0.0 } else { SHIFT }
}

/// The new page: comes in from ahead of the turn, hidden for the first part so the old page has
/// left first. `oled` drops the slide so Dark/Night only fade (DoD V2).
#[must_use]
pub fn arrive(m: PageMove, oled: bool) -> Transition {
    let insertion = Effect {
        offset: shift(m, true, distance(oled)),
        opacity: 0.0,
        opacity_window: (0.4, 1.0),
        ..Effect::IDENTITY
    };
    Transition {
        insertion,
        removal: insertion,
        pop_layout: true,
        springs: SpringPair::new(ARRIVE, LEAVE),
    }
}

/// The old page: goes the other way and is gone by halfway.
#[must_use]
pub fn leave(m: PageMove, oled: bool) -> Transition {
    let removal = Effect {
        offset: shift(m, false, distance(oled)),
        opacity: 0.0,
        opacity_window: (0.5, 1.0),
        ..Effect::IDENTITY
    };
    Transition {
        insertion: removal,
        removal,
        pop_layout: true,
        springs: SpringPair::new(ARRIVE, LEAVE),
    }
}

#[cfg(test)]
mod tests {
    use super::{PageMove, arrive, leave, swipe};
    use crate::Turn;
    use rune::Vec2;

    // DoD I1: swipes turn pages along either axis; short drags stay taps.
    #[test]
    fn swipes_turn_by_their_longer_axis() {
        let m = |turn, vertical| Some(PageMove { turn, vertical });
        assert_eq!(swipe(-120.0, 10.0), m(Turn::Forward, false));
        assert_eq!(swipe(120.0, -10.0), m(Turn::Back, false));
        assert_eq!(swipe(15.0, -150.0), m(Turn::Forward, true));
        assert_eq!(swipe(-15.0, 150.0), m(Turn::Back, true));
        assert_eq!(swipe(20.0, 20.0), None);
    }

    #[test]
    fn oled_turns_fade_without_a_slide() {
        // DoD V2, N2: Dark/Night keep an opacity-only crossfade so OLED black doesn't smear.
        let m = PageMove::default();
        assert_eq!(arrive(m, true).insertion.offset, Vec2::new(0.0, 0.0));
        assert_eq!(leave(m, true).removal.offset, Vec2::new(0.0, 0.0));
        let light = arrive(m, false).insertion.offset;
        assert!(
            light.x.abs() > 1.0,
            "Light and Sepia still slide a hint of direction"
        );
    }
}
