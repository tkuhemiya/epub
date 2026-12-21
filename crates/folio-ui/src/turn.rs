//! Page turns: which way a tap or swipe goes (DoD I1) and how a whole page arrives and leaves
//! (N2). Pages move as one sheet, never line by line, and the old and new text never overlap.

use rune::{Effect, Spring, SpringPair, Transition, Vec2};

use folio_core::Controls;
use folio_layout::Geometry;

use crate::Turn;

/// A swipe shorter than this, in points, is a tap.
pub const SWIPE_MIN: f32 = 40.0;

/// The share of the page's height, at the foot of it, that never turns it: where a finger goes to
/// bring up the phone's own bar or leave for the home screen.
const FOOT: f32 = 0.12;

/// Where the foot of the page begins. It holds the progress line whatever the page's height.
pub fn foot(g: &Geometry) -> f32 {
    g.height - (g.height * FOOT).max(g.inset_bottom)
}

/// The turn a tap asks for (I1). Only the sides turn; the middle and the foot of the page, an
/// upside-down T, don't.
#[must_use]
pub fn tapped(x: f32, y: f32, g: &Geometry, controls: &Controls) -> Option<Turn> {
    let side = g.width * controls.side_share;
    let (left, right) = (x < side, x > g.width - side);
    if y >= foot(g) || !(left || right) {
        return None;
    }
    // Mirrored for the left hand: back is on the right.
    Some(if left == controls.mirrored {
        Turn::Forward
    } else {
        Turn::Back
    })
}

/// Whether a swipe that began at this height is the page's: from the very top or the foot it is
/// meant for the phone's own bars (I3).
#[must_use]
pub fn swipeable(y: f32, g: &Geometry) -> bool {
    y > g.inset_top && y < foot(g)
}

/// How far a page travels as it arrives, in points. Short: the eye reads a hint of direction,
/// not a slide across the screen. OLED black (Dark, Night) uses 0, so the panel doesn't smear
/// (DoD V2).
const SHIFT: f32 = 18.0;

/// Under 150 ms all told (N2).
const ARRIVE: Spring = Spring::new(0.14, 0.0);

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

/// Where the page a move brings in starts from.
fn ahead(m: PageMove, distance: f32) -> Vec2 {
    let d = if m.turn == Turn::Forward {
        distance
    } else {
        -distance
    };
    if m.vertical {
        Vec2::new(0.0, d)
    } else {
        Vec2::new(d, 0.0)
    }
}

fn distance(oled: bool) -> f32 {
    if oled { 0.0 } else { SHIFT }
}

/// The new page: slides in a little from ahead of the turn, solid from its first frame, which is
/// the answer to the touch (Q2). A fade would leave that frame hard to read, and has the phone
/// draw the page twice. On OLED black (`oled`) it is simply there (DoD V2).
#[must_use]
pub fn arrive(m: PageMove, oled: bool) -> Transition {
    let insertion = Effect {
        offset: ahead(m, distance(oled)),
        ..Effect::IDENTITY
    };
    Transition {
        insertion,
        removal: insertion,
        pop_layout: true,
        springs: SpringPair::new(ARRIVE, ARRIVE),
    }
}

#[cfg(test)]
mod tests {
    use super::{PageMove, arrive, swipe};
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
    fn oled_turns_are_instant() {
        // DoD V2, N2: nothing moves in Dark and Night, so OLED black doesn't smear.
        let m = PageMove::default();
        assert_eq!(arrive(m, true).insertion.offset, Vec2::new(0.0, 0.0));
        let light = arrive(m, false).insertion.offset;
        assert!(
            light.x.abs() > 1.0,
            "Light and Sepia still slide a hint of direction"
        );
    }
}
