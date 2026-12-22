use core::num::Wrapping;

use crate::intro::state::{IntroStage, IntroState};

use crate::intro::dissolve::on_beat;
use crate::intro::scene::SETTLED_PICTURE_HEIGHT;

pub(crate) const fn baby_leaves(state: &mut IntroState) {
    let leaving = matches!(state.stage, IntroStage::ToText | IntroStage::OutOfDelivery);
    if leaving && state.dissolve == 0 {
        state.baby = None;
    }
}

pub(crate) fn baby_crosses_the_picture(state: &mut IntroState) {
    if state.stage != IntroStage::IntoDelivery || !on_beat(state.dissolve) {
        return;
    }
    let (Some(baby), Some(narrower)) = (&mut state.baby, state.pan.narrower()) else {
        return;
    };
    state.pan = narrower;
    baby.place.x += Wrapping(1);
}

pub(crate) fn baby_rises(state: &mut IntroState) {
    let rising = state.stage == IntroStage::ToScene
        && on_beat(state.dissolve)
        && state.height < SETTLED_PICTURE_HEIGHT;
    if !rising {
        return;
    }
    if let Some(baby) = &mut state.baby {
        state.height = state.height.wrapping_add(1);
        baby.place.y -= Wrapping(1);
    }
}
