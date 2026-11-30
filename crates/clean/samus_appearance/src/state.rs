use core::num::NonZeroU8;

use serde::{Deserialize, Serialize};
use types::{Action, BoostStage, WholeEnergy};

use crate::cannon::CannonDelay;
use crate::clip::{Clip, Frames, Hold, Instruction, Slowdown, Step};
use crate::colours::{ColourSequences, HurtCount, ORDINARY_READY};
use crate::dust::{Dust, DustDrawing, DustPlacement};

fn less_one(count: u8) -> Option<u8> {
    count.checked_sub(1).filter(|&left| left > 0)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Playhead {
    pub step: Step,
    pub time_left: Frames,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RunDown {
    Stays(Playhead),
    MovesOn(Step, Instruction),
}

impl Playhead {
    pub(crate) fn on(step: Step, hold: Option<Hold>, slowdowns: &[Slowdown]) -> Self {
        let time_left = hold.map_or(Frames::NONE, |hold| {
            slowdowns
                .iter()
                .fold(hold.frames(), |left, &slowdown| left.slowed(slowdown))
        });
        Self { step, time_left }
    }

    pub(crate) fn run_down(self, clip: &Clip) -> RunDown {
        if let Some(left) = less_one(self.time_left.0) {
            return RunDown::Stays(Self {
                time_left: Frames(left),
                ..self
            });
        }
        let next = self.step.next().and_then(|to| Some((to, clip.at(to)?)));
        next.map_or(RunDown::Stays(self), |(to, instruction)| {
            RunDown::MovesOn(to, instruction)
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Laps(NonZeroU8);

impl Laps {
    pub const ONE: Self = Self(NonZeroU8::MIN);
    pub const TWO: Self = Self(NonZeroU8::MIN.saturating_add(1));
    #[must_use]
    pub const fn new(count: u8) -> Option<Self> {
        match NonZeroU8::new(count) {
            Some(count) => Some(Self(count)),
            None => None,
        }
    }

    #[must_use]
    pub const fn count(self) -> u8 {
        self.0.get()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum LapsLeft {
    WithoutBooster,
    WithBooster(Laps),
}

impl LapsLeft {
    pub(crate) fn after_lap(self) -> Option<Laps> {
        match self {
            Self::WithBooster(laps) => less_one(laps.count()).and_then(Laps::new),
            Self::WithoutBooster => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Animation {
    pub playhead: Playhead,
    pub stage: BoostStage,
    pub laps_left: LapsLeft,
}

impl Animation {
    #[must_use]
    pub const fn with_playhead(self, playhead: Playhead) -> Self {
        Self { playhead, ..self }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct AppearanceState {
    pub animation: Animation,
    pub kept_action: Action,
    pub cannon: CannonDelay,
    pub colours: ColourSequences,
    pub hurt_count: HurtCount,
    pub drawn_energy: WholeEnergy,
    pub dust: Option<Dust>,
}

impl AppearanceState {
    #[must_use]
    pub const fn initialized(energy: WholeEnergy) -> Self {
        Self {
            animation: Animation {
                playhead: Playhead {
                    step: Step::FIRST,
                    time_left: Frames::NONE,
                },
                stage: BoostStage::Stage0,
                laps_left: LapsLeft::WithoutBooster,
            },
            kept_action: Action::Still,
            cannon: CannonDelay::INITIAL,
            colours: ORDINARY_READY,
            hurt_count: HurtCount::NONE,
            drawn_energy: energy,
            dust: None,
        }
    }

    #[must_use]
    pub fn draw_wall_jump_dust(&mut self, drawing: DustDrawing) -> DustPlacement {
        let (dust, placement) = drawing.prepare(self.dust);
        self.dust = dust;
        placement
    }
}
