use core::num::{NonZeroU16, Wrapping};
use serde::{Deserialize, Serialize};

use enum_map::Enum;
use render::{Colour, PALETTE_SLOTS, Palettes};
use types::Set;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, serde::Serialize)]
pub enum ColourGroup {
    Icon,
    Lit,
    Other,
    Timer,
    Visor,
}

pub(crate) fn head_for_dark(
    palettes: &mut Palettes,
    groups: &[ColourGroup; PALETTE_SLOTS],
    kept: Set<ColourGroup>,
) {
    let Palettes { current, target } = palettes;
    for ((goal, &now), &group) in target.0.iter_mut().zip(&current.0).zip(groups) {
        *goal = if kept.contains(group) {
            now
        } else {
            Colour::BLACK
        };
    }
}

const VISOR_LIT: [u16; 3] = [0, 31, 14];

pub(crate) fn light_visor(palettes: &mut Palettes, groups: &[ColourGroup; PALETTE_SLOTS]) {
    for (now, &group) in palettes.current.0.iter_mut().zip(groups) {
        if group == ColourGroup::Visor {
            *now = Colour::from_channels(VISOR_LIT);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FadeTime(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FadeStage {
    Start,
    Toward(NonZeroU16),
    Goal,
    End,
}

impl FadeTime {
    pub const START: Self = Self(0);

    fn stage(self, steps: u8) -> FadeStage {
        let Some(before) = self.0.checked_sub(1) else {
            return FadeStage::Start;
        };
        let Some(left) = u16::from(steps).checked_sub(before) else {
            return FadeStage::End;
        };
        let Some(remaining) = NonZeroU16::new(left) else {
            return FadeStage::Goal;
        };
        FadeStage::Toward(remaining)
    }

    #[must_use]
    pub fn is_last(self, steps: u8) -> bool {
        self.stage(steps) == FadeStage::End
    }

    #[must_use]
    pub fn next(self, steps: u8) -> Option<Self> {
        if self.is_last(steps) {
            None
        } else {
            Some(Self(self.0.saturating_add(1)))
        }
    }
}

pub(crate) fn fade(palettes: &mut Palettes, t: FadeTime, steps: u8) {
    let Palettes { current, target } = palettes;
    match t.stage(steps) {
        FadeStage::Start | FadeStage::End => {}
        FadeStage::Toward(left) => {
            for (now, &goal) in current.0.iter_mut().zip(&target.0) {
                *now = faded(*now, goal, left);
            }
        }
        FadeStage::Goal => current.clone_from(target),
    }
}

const CHANNEL_SCALE: Wrapping<u16> = Wrapping(256);

fn faded(now: Colour, goal: Colour, left: NonZeroU16) -> Colour {
    let blend = |channel: u16, target| {
        let share = Wrapping((Wrapping(channel.abs_diff(target)) * CHANNEL_SCALE).0 / left);
        let scaled = Wrapping(channel) * CHANNEL_SCALE;
        let sum = if target < channel {
            scaled - share
        } else {
            scaled + share
        };
        let [high, _] = sum.0.to_be_bytes();
        u16::from(high)
    };
    let [red, green, blue] = now.channels();
    let [goal_red, goal_green, goal_blue] = goal.channels();
    Colour::from_channels([
        blend(red, goal_red),
        blend(green, goal_green),
        blend(blue, goal_blue),
    ])
}
