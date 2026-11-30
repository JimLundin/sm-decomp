use types::Colour;
use types::brightness::Brightness;
use types::flight::{FlightStage, MusicRequest, Scene, State, TypedLetter, WholePlace};
use types::plane::{PlaneTransform, transform};
use types::sprite_budget::Draw;

use crate::drawing::{DrawnSprite, budget_draws, drawn};
use crate::rules::Rules;
use crate::sprites::{alternate, drift, rush};
use crate::stages::{MusicQueue, StageEvents, advance};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RandomDraws {
    Zero,
    One,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlightView {
    /// Draw the gunship plane with sprites.
    GunshipPlane,
    /// Draw the tiled station picture with sprites.
    StationTiles,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaneOverflow {
    /// Samples outside the gunship picture are transparent.
    Transparent,
    /// No plane overflow selection is active in the tiled view.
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
pub struct FrameReport {
    pub plane: PlaneTransform,
    pub view: FlightView,
    pub origin: WholePlace,
    pub flash: Colour,
    pub sprites: Vec<DrawnSprite>,
    pub budget: Vec<Draw>,
    pub random_draws: RandomDraws,
    pub typed: Option<TypedLetter>,
    pub brightness: Brightness,
    pub music: Vec<MusicRequest>,
    pub done: bool,
}

/// Finishes one flight frame. A borrowed cut keeps the previous report without stepping.
pub fn step(state: &mut State, scene: &Scene, music: MusicQueue, rules: Rules) -> FrameReport {
    let random_draws = random_draws(state.stage);
    alternate(&mut state.sprites);
    let StageEvents {
        typed,
        music: requests,
    } = advance(state, scene, music, rules);
    if state.stage == FlightStage::RushingIn {
        rush(&mut state.sprites, &mut state.pose.scroll);
    }
    drift(&mut state.sprites);
    let sprites = drawn(&state.sprites, &scene.looks);
    FrameReport {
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
pub fn hands_on(state: &State) -> Option<Brightness> {
    (state.stage == FlightStage::Done).then_some(state.brightness)
}
