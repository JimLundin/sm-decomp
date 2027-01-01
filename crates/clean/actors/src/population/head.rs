use crate::bosses::ridley::fight::picture::FightPictureInputs;
use crate::bosses::ridley::flight::Fight;
use crate::bosses::ridley::phase::{RidleyPassage, RidleyPhase};
use crate::bosses::ridley::{CeresRidley, RidleyFrame, RidleyRun, RidleySetup};
use crate::passage_fade::FadeSteps;
use crate::population::inputs::GameFrames;
use crate::warning::picture::{WarningContent, WarningForeground};
use crate::warning::state::WarningState;
use crate::warning::{WarningEffects, WarningInputs, WarningTurnMode, step_with_rules};
use types::options::Language;

#[derive(Clone, Copy, Debug)]
pub struct HeadInputs {
    pub fight: Fight,
    pub passage: RidleyPassage,
    pub finished: GameFrames,
    pub picture: FightPictureInputs,
}

#[derive(Clone, Copy)]
pub struct WarningVisit<'a, T> {
    pub mode: WarningTurnMode,
    pub fade_steps: FadeSteps,
    pub language: Language,
    pub foreground: WarningForeground,
    pub content: &'a WarningContent<'a, T>,
}

impl<T> WarningVisit<'_, T> {
    pub(super) fn step<'a>(
        &'a self,
        state: &mut WarningState,
        finished: GameFrames,
        replacement: &super::Replacement<'a, T>,
    ) -> WarningEffects<'a, T> {
        let inputs = WarningInputs {
            mode: self.mode,
            finished,
            fade_steps: self.fade_steps,
            language: self.language,
            foreground: self.foreground,
        };
        let (content, rules) = match replacement {
            super::Replacement::Selected(e) => (e.content, e.warning),
            super::Replacement::Reference | super::Replacement::Waiting => {
                (self.content, crate::warning::WarningRules::REFERENCE)
            }
        };
        step_with_rules(state, inputs, content, rules)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum HeadReport<'a, T> {
    Ridley(Box<RidleyRun>),
    Warning {
        state: WarningState,
        effects: Box<WarningEffects<'a, T>>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopulationRefusal {
    Station,
    Attack,
    Retreat,
    Warning,
}

pub fn run_ridley(
    ridley: CeresRidley,
    frame: RidleyFrame,
    setup: RidleySetup<'_>,
) -> Result<RidleyRun, PopulationRefusal> {
    runs_in(&ridley.phase)?;
    let run = ridley.run(frame, setup);
    if matches!(run.ridley.phase, RidleyPhase::FakeRetreat) {
        Err(PopulationRefusal::Retreat)
    } else {
        Ok(run)
    }
}

const fn runs_in(phase: &RidleyPhase) -> Result<(), PopulationRefusal> {
    match phase {
        RidleyPhase::Attacking(_) => Err(PopulationRefusal::Attack),
        RidleyPhase::FakeRetreat => Err(PopulationRefusal::Retreat),
        RidleyPhase::Getaway(
            crate::bosses::ridley::getaway::progress::GetawayState::WarningReady,
        ) => Err(PopulationRefusal::Warning),
        RidleyPhase::Getaway(_)
        | RidleyPhase::Awake
        | RidleyPhase::BodyFading { .. }
        | RidleyPhase::EyeFading { .. }
        | RidleyPhase::Holding
        | RidleyPhase::Retreating
        | RidleyPhase::CoastingAbove(_)
        | RidleyPhase::InFlight(_)
        | RidleyPhase::ReadyToRoar { .. }
        | RidleyPhase::Roaring { .. }
        | RidleyPhase::Waiting { .. } => Ok(()),
    }
}
