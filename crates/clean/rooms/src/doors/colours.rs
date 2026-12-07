use core::num::{NonZeroU16, Wrapping};
use serde::{Deserialize, Serialize};

use enum_map::Enum;
use render::Colour;
use types::Set;

pub const COLOURS: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum)]
pub enum ColourGroup {
    Icon,
    Lit,
    Other,
    Timer,
    Visor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    pub screen: [Colour; COLOURS],
    pub goal: [Colour; COLOURS],
}

pub fn head_for_dark(
    palette: &mut Palette,
    groups: &[ColourGroup; COLOURS],
    kept: Set<ColourGroup>,
) {
    for ((goal, &now), &group) in palette.goal.iter_mut().zip(&palette.screen).zip(groups) {
        *goal = if kept[group] { now } else { Colour::BLACK };
    }
}

const VISOR_LIT: [u16; 3] = [0, 31, 14];

pub fn light_visor(palette: &mut Palette, groups: &[ColourGroup; COLOURS]) {
    for (now, &group) in palette.screen.iter_mut().zip(groups) {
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
        u16::from(steps)
            .checked_sub(before)
            .map_or(FadeStage::End, |left| {
                NonZeroU16::new(left).map_or(FadeStage::Goal, FadeStage::Toward)
            })
    }

    #[must_use]
    pub fn is_last(self, steps: u8) -> bool {
        self.stage(steps) == FadeStage::End
    }

    #[must_use]
    pub fn next(self, steps: u8) -> Option<Self> {
        (!self.is_last(steps)).then(|| Self(self.0.saturating_add(1)))
    }
}

pub fn fade(palette: &mut Palette, t: FadeTime, steps: u8) {
    match t.stage(steps) {
        FadeStage::Start | FadeStage::End => {}
        FadeStage::Toward(left) => {
            for (now, &goal) in palette.screen.iter_mut().zip(&palette.goal) {
                *now = faded(*now, goal, left);
            }
        }
        FadeStage::Goal => palette.screen = palette.goal,
    }
}

const CHANNEL_SCALE: Wrapping<u16> = Wrapping(256);

fn faded(now: Colour, goal: Colour, left: NonZeroU16) -> Colour {
    let mut channels = now.channels();
    for (channel, goal) in channels.iter_mut().zip(goal.channels()) {
        let share = Wrapping((Wrapping(channel.abs_diff(goal)) * CHANNEL_SCALE).0 / left);
        let scaled = Wrapping(*channel) * CHANNEL_SCALE;
        let sum = if goal < *channel {
            scaled - share
        } else {
            scaled + share
        };
        let [high, _] = sum.0.to_be_bytes();
        *channel = u16::from(high);
    }
    Colour::from_channels(channels)
}
