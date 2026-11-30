use types::Colour;
use types::brightness::Brightness;
use types::flight::{
    FlightStage, MusicRequest, Scene, State, TypedLetter, WholePlace, whole_pixels,
};
use types::sprite_budget::Draw;

use crate::drawing::{DrawnSprite, budget_draws, drawn};
use crate::plane::{PlaneTransform, transform};
use crate::rules::Rules;
use crate::sprites::{alternate, drift, rush};
use crate::stages::{MusicQueue, StageEvents, advance};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RandomDraws {
    Zero,
    One,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrameReport {
    pub transform: PlaneTransform,
    pub scroll: WholePlace,
    pub flash: Colour,
    pub sprites: Vec<DrawnSprite>,
    pub budget: Vec<Draw>,
    pub random_draws: RandomDraws,
    pub typed: Option<TypedLetter>,
    pub brightness: Brightness,
    pub music: Vec<MusicRequest>,
    pub done: bool,
}

pub fn step(state: &mut State, scene: &Scene, music: MusicQueue, rules: Rules) -> FrameReport {
    let random_draws = random_draws(state.stage);
    alternate(&mut state.sprites);
    let StageEvents {
        typed,
        music: requests,
    } = advance(state, scene, music, rules);
    if state.stage == FlightStage::RushingIn {
        rush(&mut state.sprites, &mut state.plane);
    }
    drift(&mut state.sprites);
    let sprites = drawn(&state.sprites, &scene.looks);
    FrameReport {
        transform: transform(&state.plane),
        scroll: whole_pixels(state.plane.position),
        flash: state.flash,
        budget: budget_draws(&sprites),
        sprites,
        random_draws,
        typed,
        brightness: state.brightness,
        music: requests,
        done: state.stage == FlightStage::Done,
    }
}

fn random_draws(stage: FlightStage) -> RandomDraws {
    if stage == FlightStage::Done {
        RandomDraws::Zero
    } else {
        RandomDraws::One
    }
}

#[must_use]
pub fn hands_on(state: &State) -> Option<Brightness> {
    (state.stage == FlightStage::Done).then_some(state.brightness)
}
