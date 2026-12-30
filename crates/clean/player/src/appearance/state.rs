use crate::appearance::clip::BoostStage;
use crate::appearance::progress::ClipProgress;
use crate::pose::Action;
use serde::{Deserialize, Serialize};
use types::bounded::Bounded;
use types::item_controls::ItemControlOutcome;
use types::{WholeEnergy, bounded_quantity};

use crate::appearance::cannon::CannonDelay;
use crate::appearance::colours::{ColourSequences, HurtCount, ORDINARY_READY};
use crate::appearance::dust::{Dust, DustDraw, DustDrawing, DustPlacement};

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
            Self::WithBooster(Laps(laps)) => Laps::admitted(laps.predecessor()),
            Self::WithoutBooster => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Animation {
    pub progress: ClipProgress,
    pub stage: BoostStage,
    pub laps_left: LapsLeft,
}

impl Animation {
    #[must_use]
    pub const fn with_progress(self, progress: ClipProgress) -> Self {
        Self { progress, ..self }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Appearance {
    pub animation: Animation,
    pub kept_action: Action,
    pub cannon: CannonDelay,
    pub colours: ColourSequences,
    pub hurt_count: HurtCount,
    pub drawn_energy: WholeEnergy,
    pub dust: Option<Dust>,
}

impl Appearance {
    pub const fn hold_cannon(&mut self, cannon: CannonDelay) {
        self.cannon = cannon;
    }

    #[must_use]
    pub const fn initialized(energy: WholeEnergy) -> Self {
        Self {
            animation: Animation {
                progress: ClipProgress::INITIAL,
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

    pub const fn prepare_action(&mut self, action: Action) {
        self.kept_action = action;
    }

    #[must_use]
    pub fn after_item_controls(self, outcome: ItemControlOutcome) -> Self {
        Self {
            cannon: self.cannon.after(outcome),
            ..self
        }
    }

    #[must_use]
    pub fn draw_kick_dust(&mut self, drawing: DustDrawing) -> DustPlacement {
        let DustDraw { dust, placement } = drawing.prepare(self.dust);
        self.dust = dust;
        placement
    }
}
