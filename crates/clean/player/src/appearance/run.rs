use crate::pose::Action;
use sound::{CueId, EffectBatch, EffectOffer, EffectRefusal, SoundsWaiting};
use types::Item;

use crate::appearance::clip::{BoostStage, Pace, Paces};
use crate::appearance::inputs::Inputs;
use crate::appearance::rules::AppearanceRules;
use crate::appearance::state::{Animation, LapsLeft};

pub enum BoostSound<'turn> {
    Observed(SoundsWaiting),
    Live(&'turn mut EffectBatch),
}

impl BoostSound<'_> {
    pub(super) const fn reborrow(&mut self) -> BoostSound<'_> {
        match self {
            &mut Self::Observed(waiting) => BoostSound::Observed(waiting),
            Self::Live(batch) => BoostSound::Live(batch),
        }
    }

    pub(super) fn at_offer(&mut self, offer: EffectOffer) -> Result<SoundsWaiting, EffectRefusal> {
        match self {
            &mut Self::Observed(waiting) => Ok(waiting),
            Self::Live(batch) => Ok(batch.offer(offer)?.waiting),
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum RunPace {
    Plain,
    Boosted(BoostStage),
}

impl Paces {
    pub(crate) fn for_stride(&self, pace: RunPace) -> &Pace {
        match pace {
            RunPace::Plain => &self.plain,
            RunPace::Boosted(stage) => &self.boosted[stage],
        }
    }
}

#[must_use]
pub(crate) fn stride(inputs: &Inputs, stage: BoostStage) -> Option<RunPace> {
    if inputs.figure.pose.action == Action::Running && inputs.dash.is_dashing_on() {
        let pace = if inputs.items.switched_on().contains(Item::SpeedBooster) {
            RunPace::Boosted(stage)
        } else {
            RunPace::Plain
        };
        Some(pace)
    } else {
        None
    }
}

#[must_use]
pub(crate) const fn next_stage(stage: BoostStage) -> BoostStage {
    match stage {
        BoostStage::Stage0 => BoostStage::Stage1,
        BoostStage::Stage1 => BoostStage::Stage2,
        BoostStage::Stage2 => BoostStage::Stage3,
        BoostStage::Stage3 | BoostStage::Boosting => BoostStage::Boosting,
    }
}

const FALLBACK_BOOST_STAGE: BoostStage = BoostStage::Stage3;

#[must_use]
pub(crate) fn boosting_lap_stage(waiting: SoundsWaiting) -> BoostStage {
    BoostStage::ALL
        .get(usize::from(waiting.get()))
        .copied()
        .unwrap_or(FALLBACK_BOOST_STAGE)
}

#[must_use]
pub(crate) fn dash_began(
    animation: Animation,
    inputs: &Inputs,
    rules: &AppearanceRules,
) -> Animation {
    if inputs.dash.has_begun() {
        let laps_left = if inputs.items.switched_on().contains(Item::SpeedBooster) {
            LapsLeft::WithBooster(rules.laps_per_stage[BoostStage::Stage0])
        } else {
            LapsLeft::WithoutBooster
        };
        Animation {
            stage: BoostStage::Stage0,
            laps_left,
            ..animation
        }
    } else {
        animation
    }
}

#[must_use]
pub(crate) const fn dash_lost(animation: Animation, inputs: &Inputs) -> Animation {
    if inputs.dash.is_lost() {
        Animation {
            stage: BoostStage::Stage0,
            laps_left: LapsLeft::WithoutBooster,
            ..animation
        }
    } else {
        animation
    }
}

pub(crate) struct BoostedRestart {
    pub pace: BoostStage,
    pub sound: Option<EffectOffer>,
}

pub(crate) enum LapEnd {
    RestartPlain,
    Boosted {
        after: Animation,
        restart: Option<BoostedRestart>,
    },
}

pub(crate) fn lap_end(
    inputs: &Inputs,
    animation: Animation,
    rules: &AppearanceRules,
    sound: &mut BoostSound<'_>,
) -> Result<LapEnd, EffectRefusal> {
    if inputs.items.switched_on().contains(Item::SpeedBooster) {
        match animation.laps_left.after_lap() {
            Some(laps) => Ok(LapEnd::Boosted {
                after: Animation {
                    laps_left: LapsLeft::WithBooster(laps),
                    ..animation
                },
                restart: None,
            }),
            None => next_stage_lap(animation, rules, sound),
        }
    } else {
        Ok(LapEnd::RestartPlain)
    }
}

fn next_stage_lap(
    animation: Animation,
    rules: &AppearanceRules,
    sound: &mut BoostSound<'_>,
) -> Result<LapEnd, EffectRefusal> {
    let new_stage = next_stage(animation.stage);
    let restart = if new_stage == BoostStage::Boosting && animation.stage != BoostStage::Boosting {
        let offer = EffectOffer::usual(CueId::Boosting);
        BoostedRestart {
            pace: boosting_lap_stage(sound.at_offer(offer)?),
            sound: Some(offer),
        }
    } else {
        BoostedRestart {
            pace: new_stage,
            sound: None,
        }
    };
    Ok(LapEnd::Boosted {
        after: Animation {
            stage: new_stage,
            laps_left: LapsLeft::WithBooster(rules.laps_per_stage[restart.pace]),
            ..animation
        },
        restart: Some(restart),
    })
}
