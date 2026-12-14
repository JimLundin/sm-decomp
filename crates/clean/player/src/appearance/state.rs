use crate::appearance::clip::{BoostStage, Clip, ClipSlowdown, Frames, Hold, Instruction, Step};
use crate::pose::Action;
use serde::{Deserialize, Serialize};
use types::bounded::Bounded;
use types::item_controls::ItemControlOutcome;
use types::{WholeEnergy, bounded_quantity};

use crate::appearance::cannon::CannonDelay;
use crate::appearance::colours::{ColourSequences, HurtCount, ORDINARY_READY};
use crate::appearance::dust::{Dust, DustDrawing, DustPlacement};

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
    pub(crate) fn on(step: Step, hold: Option<Hold>, slowdowns: &[ClipSlowdown]) -> Self {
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

const MOST_LAPS: u16 = 255;

bounded_quantity! {
    pub struct Laps(Bounded<u8, 1, MOST_LAPS>) as u8;
}

impl Laps {
    pub const ONE: Self = Self(Bounded::LOWEST);
    pub const TWO: Self = Self(Self::ONE.0.saturating_successor());

    #[must_use]
    pub const fn count(self) -> u8 {
        self.get()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum LapsLeft {
    WithoutBooster,
    WithBooster(Laps),
}

impl LapsLeft {
    pub(crate) const fn after_lap(self) -> Option<Laps> {
        match self {
            Self::WithBooster(laps) => Laps::admitted(laps.0.predecessor()),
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

    /// One item-controls opportunity (`CannonItemDelay`). Only the cannon delay changes, so the
    /// opportunity can run on its own while the rest of her appearance turn is absent; the
    /// ordinary turn applies its outcome through here too.
    #[must_use]
    pub fn after_item_controls(self, outcome: ItemControlOutcome) -> Self {
        Self {
            cannon: self.cannon.after(outcome),
            ..self
        }
    }

    #[must_use]
    pub fn draw_wall_jump_dust(&mut self, drawing: DustDrawing) -> DustPlacement {
        let (dust, placement) = drawing.prepare(self.dust);
        self.dust = dust;
        placement
    }
}
