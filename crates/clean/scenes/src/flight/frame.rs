use crate::flight::state::{FlightMusic, FlightStage, Scene, State, TypedLetter, WholePlace};
use render::Colour;
use render::light::ScreenLight;
use render::plane::{PlaneTransform, transform};
use render::sprite_budget::Draw;

use crate::fade_rhythm::Rules;
use crate::flight::drawing::{DrawnSprite, budget_draws, drawn};
use crate::flight::sprites::{advance_vortex, drift, rush};
use crate::flight::stages::{StageEvents, advance};
use crate::music::TrackReply;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RandomDraws {
    Zero,
    One,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlightView {
    GunshipPlane,
    StationTiles,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaneOverflow {
    Transparent,
    Cleared,
}

impl FlightView {
    const fn for_stage(stage: FlightStage) -> Self {
        match stage {
            FlightStage::Starting
            | FlightStage::WaitingForMusic
            | FlightStage::RushingIn
            | FlightStage::FlyingAway => Self::GunshipPlane,
            FlightStage::Label(_) | FlightStage::FadingOut | FlightStage::Done => {
                Self::StationTiles
            }
        }
    }

    #[must_use]
    pub const fn plane_overflow(self) -> PlaneOverflow {
        match self {
            Self::GunshipPlane => PlaneOverflow::Transparent,
            Self::StationTiles => PlaneOverflow::Cleared,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlightReport {
    pub plane: PlaneTransform,
    pub view: FlightView,
    pub origin: WholePlace,
    pub flash: Colour,
    pub sprites: Vec<DrawnSprite>,
    pub budget: Vec<Draw>,
    pub random_draws: RandomDraws,
    pub typed: Option<TypedLetter>,
    pub brightness: ScreenLight,
    pub music: Vec<FlightMusic>,
    pub done: bool,
}

pub fn step(state: &mut State, scene: &Scene, music: TrackReply, rules: Rules) -> FlightReport {
    let random_draws = random_draws(state.stage);
    advance_vortex(&mut state.sprites, &scene.vortex);
    let StageEvents {
        typed,
        music: requests,
    } = advance(state, scene, music, rules);
    if state.stage == FlightStage::RushingIn {
        rush(&mut state.sprites, &mut state.pose.scroll);
    }
    drift(&mut state.sprites);
    let sprites = drawn(&state.sprites, scene);
    FlightReport {
        plane: transform(state.pose),
        view: FlightView::for_stage(state.stage),
        origin: scene.origin,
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
pub fn hands_on(state: &State) -> Option<ScreenLight> {
    (state.stage == FlightStage::Done).then_some(state.brightness)
}
