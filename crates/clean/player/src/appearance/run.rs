use crate::pose::Action;
use types::Item;

use crate::appearance::clip::{BoostStage, Pace, Paces};
use crate::appearance::inputs::{Inputs, SoundsWaiting};
use crate::appearance::rules::AppearanceRules;
use crate::appearance::sounds::Sound;
use crate::appearance::state::{Animation, LapsLeft};

#[must_use]
pub fn stride<'p>(inputs: &Inputs, paces: &'p Paces, stage: BoostStage) -> Option<&'p Pace> {
    let running = inputs.figure.pose.action == Action::Running;
    if !running || !inputs.dash.dashing_as_the_clip_moves_on() {
        return None;
    }
    Some(if inputs.items.switched_on()[Item::SpeedBooster] {
        &paces.boosted[stage]
    } else {
        &paces.plain
    })
}

#[must_use]
pub const fn next_stage(stage: BoostStage) -> BoostStage {
    match stage {
        BoostStage::Stage0 => BoostStage::Stage1,
        BoostStage::Stage1 => BoostStage::Stage2,
        BoostStage::Stage2 => BoostStage::Stage3,
        BoostStage::Stage3 | BoostStage::Boosting => BoostStage::Boosting,
    }
}

const BOOSTING_LAP_STAGE_MANY_WAITING: BoostStage = BoostStage::Stage3;

#[must_use]
pub fn boosting_lap_stage(waiting: SoundsWaiting) -> BoostStage {
    BoostStage::ALL
        .get(usize::from(waiting.get()))
        .copied()
        .unwrap_or(BOOSTING_LAP_STAGE_MANY_WAITING)
}

#[must_use]
pub fn dash_began(animation: Animation, inputs: &Inputs, rules: &AppearanceRules) -> Animation {
    if !inputs.dash.began() {
        return animation;
    }
    let laps_left = if inputs.items.switched_on()[Item::SpeedBooster] {
        LapsLeft::WithBooster(rules.laps_per_stage[BoostStage::Stage0])
    } else {
        LapsLeft::WithoutBooster
    };
    Animation {
        stage: BoostStage::Stage0,
        laps_left,
        ..animation
    }
}

#[must_use]
pub const fn dash_lost(animation: Animation, inputs: &Inputs) -> Animation {
    if !inputs.dash.lost() {
        return animation;
    }
    Animation {
        stage: BoostStage::Stage0,
        laps_left: LapsLeft::WithoutBooster,
        ..animation
    }
}

pub enum LapEnd {
    ContinueClip,
    RestartPlain,
    RestartBoosted {
        pace: BoostStage,
        sound: Option<Sound>,
    },
}

pub fn lap_end(inputs: &Inputs, animation: &mut Animation, rules: &AppearanceRules) -> LapEnd {
    if !inputs.items.switched_on()[Item::SpeedBooster] {
        return LapEnd::RestartPlain;
    }
    if let Some(laps) = animation.laps_left.after_lap() {
        animation.laps_left = LapsLeft::WithBooster(laps);
        return LapEnd::ContinueClip;
    }
    let new_stage = next_stage(animation.stage);
    let starts_boosting =
        new_stage == BoostStage::Boosting && animation.stage != BoostStage::Boosting;
    let (pace, sound) = if starts_boosting {
        (
            boosting_lap_stage(inputs.sounds_waiting),
            Some(Sound::Boosting),
        )
    } else {
        (new_stage, None)
    };
    animation.stage = new_stage;
    animation.laps_left = LapsLeft::WithBooster(rules.laps_per_stage[pace]);
    LapEnd::RestartBoosted { pace, sound }
}
