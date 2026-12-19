use types::{Pair, Px};

use crate::bosses::ridley::outcome::RidleyOutcome;
use crate::population::rules::Rules;
use crate::population::stage::{Shake, Stage};

const LOW_12_BITS: u16 = 0x0FFF;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GameFrames(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Inputs {
    pub her: Pair<Px>,
    pub stage: Stage,
    pub random: u16,
    pub shake_frames_left: u16,
    pub ridley: RidleyOutcome,
}

impl Inputs {
    #[must_use]
    pub const fn she_is_near(&self, door: Pair<Px>, reach: u16) -> bool {
        gap(door.x, self.her.x) < reach && gap(door.y, self.her.y) < reach
    }

    #[must_use]
    pub const fn escape_shake(&self, rules: &Rules) -> Option<Shake> {
        if !matches!(self.stage, Stage::Escape) || self.shake_frames_left != 0 {
            return None;
        }
        if self.random & LOW_12_BITS < rules.strong_below {
            Some(rules.strong)
        } else {
            Some(rules.small)
        }
    }
}

const fn gap(door: Px, her: Px) -> u16 {
    door.0.wrapping_sub(her.0).cast_signed().unsigned_abs()
}
