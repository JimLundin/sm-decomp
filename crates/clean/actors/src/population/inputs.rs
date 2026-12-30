use types::{Pair, Px};

use crate::bosses::ridley::outcome::RidleyOutcome;
use crate::population::rules::Rules;
use crate::population::stage::{Shake, Stage};

const LOW_12_BITS: u16 = 0x0FFF;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GameFrames(pub u16);

impl GameFrames {
    #[must_use]
    pub const fn is_multiple_of(self, period: u16) -> bool {
        self.0.is_multiple_of(period)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Inputs {
    pub samus: Pair<Px>,
    pub stage: Stage,
    pub random: u16,
    pub shake_frames_left: u16,
    pub ridley: RidleyOutcome,
}

impl Inputs {
    #[must_use]
    pub const fn is_near(&self, door: Pair<Px>, reach: u16) -> bool {
        types::pixel_distance(door.x, self.samus.x) < reach
            && types::pixel_distance(door.y, self.samus.y) < reach
    }

    #[must_use]
    pub const fn escape_shake(&self, rules: &Rules) -> Option<Shake> {
        if !matches!(self.stage, Stage::Escape) || self.shake_frames_left != 0 {
            None
        } else {
            Some(self.shake_strength(rules))
        }
    }

    const fn shake_strength(&self, rules: &Rules) -> Shake {
        if self.random & LOW_12_BITS < rules.strong_below {
            rules.strong
        } else {
            rules.small
        }
    }
}
