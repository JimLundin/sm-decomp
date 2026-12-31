use crate::flight::state::{FlightStage, Scene, State, TypedLetter, WholePlace};
use render::budget;
use render::light::ScreenLight;
use render::plane::{PlaneTransform, transform};
use render::sprite::SpriteFrame;
use render::{Colour, NoOwnerSet};
use sound::{MusicReply, MusicRequest};

use crate::fade_rhythm::Rules;
use crate::flight::drawing::{DrawnSprite, FlightPicture, drawn};
use crate::flight::stages::{FlightPictureRequest, StageEvents};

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
    pub sprite_frame: SpriteFrame,
    pub random_draws: RandomDraws,
    pub typed: Option<TypedLetter>,
    pub brightness: ScreenLight,
    pub picture_requests: Vec<FlightPictureRequest>,
    pub music: Vec<MusicRequest>,
    pub music_sample: Option<MusicReply>,
    pub completion: Completion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum Completion {
    Flying,
    Arrived,
}

impl FlightReport {
    #[must_use]
    pub const fn has_arrived(&self) -> bool {
        matches!(self.completion, Completion::Arrived)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Flight {
    pub scene: Scene,
    pub rules: Rules,
    pub sprite_budget: budget::Rules,
}

impl Flight {
    pub fn step(
        &self,
        current: &mut State,
        music: &MusicReply,
    ) -> Result<FlightReport, NoOwnerSet> {
        let mut state = *current;
        let random_draws = random_draws(state.stage);
        let StageEvents {
            typed,
            picture_requests,
            music: requests,
            music_sample,
        } = self.advance(&mut state, music);
        let FlightPicture {
            sprites,
            sprite_frame,
        } = drawn(&state.sprites, &self.scene, self.sprite_budget)?;
        current.commit(state);
        Ok(FlightReport {
            plane: transform(state.pose),
            view: FlightView::for_stage(state.stage),
            origin: self.scene.origin,
            flash: state.flash,
            sprites,
            sprite_frame,
            random_draws,
            typed,
            brightness: state.brightness,
            picture_requests,
            music: requests,
            music_sample,
            completion: if state.stage == FlightStage::Done {
                Completion::Arrived
            } else {
                Completion::Flying
            },
        })
    }

    fn advance(&self, state: &mut State, music: &MusicReply) -> StageEvents {
        state.sprites.advance_vortex(&self.scene.vortex);
        let events = state.advance_stage(&self.scene, music, self.rules);
        if state.stage == FlightStage::RushingIn {
            state.rush();
        }
        state.sprites.drift();
        events
    }
}

impl State {
    const fn commit(&mut self, state: Self) {
        *self = state;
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
    if state.stage == FlightStage::Done {
        Some(state.brightness)
    } else {
        None
    }
}
