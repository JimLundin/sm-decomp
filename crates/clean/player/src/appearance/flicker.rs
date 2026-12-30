use types::{Parity, PushFrames, Set};

use crate::appearance::inputs::Activity;
use crate::health::ProtectionFrames;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TimedSpecialColour {
    #[default]
    Inactive,
    Active,
}

impl TimedSpecialColour {
    #[must_use]
    pub fn during(activities: &Set<Activity>) -> Self {
        if activities.contains(Activity::SpecialColourTime) {
            Self::Active
        } else {
            Self::Inactive
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OrdinaryBodyDraw {
    pub protection_while_drawn: ProtectionFrames,
    pub push_time: PushFrames,
    pub timed_special_colour: TimedSpecialColour,
    pub finished_frame_parity: Parity,
}

impl OrdinaryBodyDraw {
    #[must_use]
    pub fn is_body_drawn(self) -> bool {
        self.protection_while_drawn == ProtectionFrames::ZERO
            || self.push_time != PushFrames::NONE
            || self.timed_special_colour == TimedSpecialColour::Active
            || matches!(self.finished_frame_parity, Parity::Even)
    }
}

#[must_use]
pub fn push_at_draw(before_samus_moves: PushFrames, hit: Option<PushFrames>) -> PushFrames {
    hit.filter(|&push| push != PushFrames::NONE)
        .unwrap_or(before_samus_moves)
}
