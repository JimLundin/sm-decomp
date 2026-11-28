//! The fade's steps taken: how far a door's fade has brought the screen when the room's actors
//! run. The shaft's lights, the overlay's turns and the warning's glow read it.

use types::passage_fade::PassageFade;

/// Spec: `FadeStepsTaken`. How many steps of a door's fade the passage has taken when the
/// actors run, 0 to 14. It is 0 outside a door's fade, the screen's brightness coming up at
/// the arrival included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FadeSteps(u8);

impl FadeSteps {
    /// The most steps a door's fade takes.
    pub const MOST: u8 = 14;
    /// No step of a door's fade taken.
    pub const NONE: Self = Self(0);

    /// This many steps, or none past the most a fade takes.
    #[must_use]
    pub const fn new(steps: u8) -> Option<Self> {
        if steps <= Self::MOST {
            Some(Self(steps))
        } else {
            None
        }
    }

    /// Spec: `FadeStepsTaken`. The steps taken on the passage's fade as it stands when the
    /// actors run. The passage darkens the colours before the actors run, so `Darkening(t)` has
    /// taken `t + 1` steps; it brightens them after, so `Brightening(t)` has taken `t`, and the
    /// fade in's first frame of work none. Outside a fade, none.
    #[must_use]
    pub const fn taken(fade: Option<PassageFade>) -> Self {
        match fade {
            Some(PassageFade::Darkening(t)) => Self(t.get().saturating_add(1)),
            Some(PassageFade::Brightening(t)) => Self(t.get()),
            None => Self::NONE,
        }
    }

    /// How many steps it is.
    #[must_use]
    pub const fn steps(self) -> u8 {
        self.0
    }

    /// Whether a door's fade has taken a step: a palette fade is under way.
    #[must_use]
    pub const fn under_way(self) -> bool {
        self.0 != Self::NONE.0
    }
}
