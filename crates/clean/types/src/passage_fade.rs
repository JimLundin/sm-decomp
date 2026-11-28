//! A door's passage fade, as world-doors' phase stands when a room's actors run: the screen
//! darkening as she leaves a room, or brightening as she enters the next.

use serde::{Deserialize, Serialize};

/// The last frame of work of the darkening on which a room's actors run.
const LAST_DARKENING: u8 = 13;
/// The last frame of work of the brightening.
const LAST_BRIGHTENING: u8 = 14;

/// The frame of work a fade is on, `t`, counted from 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FadeFrame(u8);

impl FadeFrame {
    /// The fade's `t`-th frame of work, counted from 0.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

/// A door's passage fade under way, listed alphabetically; the order means nothing.
///
/// Outside a door's fade (the screen's brightness coming up at the arrival included, and a
/// passage's frames before its fade) a caller holds none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PassageFade {
    /// The next room's colours brightening in, `t` 0 to 14.
    Brightening(FadeFrame),
    /// The old room's colours darkening out, `t` 0 to 13: the actors don't run in its last step.
    Darkening(FadeFrame),
}

impl PassageFade {
    /// The brightening on frame of work `t`, or none past its last (14).
    #[must_use]
    pub const fn brightening(t: u8) -> Option<Self> {
        if t <= LAST_BRIGHTENING {
            Some(Self::Brightening(FadeFrame(t)))
        } else {
            None
        }
    }

    /// The darkening on frame of work `t`, or none past its last on which the actors run (13).
    #[must_use]
    pub const fn darkening(t: u8) -> Option<Self> {
        if t <= LAST_DARKENING {
            Some(Self::Darkening(FadeFrame(t)))
        } else {
            None
        }
    }
}
