use super::audio::Content as AudioContent;
use super::{AdmissionFault, MovementContent, MovementInputs, ProductionFault, Unsupported};
use player::appearance::{Air, Figure, LandingAtmosphereCleared, UnsupportedAir};
use serde::{Deserialize, Serialize};
use sound::frame::FrameCadence;
use sound::{CueId, Offer, OfferCurrent, QueueAllowance};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub movement: player::movement::Samus,
    pub figure: player::appearance::Figure,
    pub audio: Box<sound::State>,
}

impl State {
    pub(super) fn validate(
        &self,
        content: &MovementContent,
        audio: &AudioContent,
    ) -> Result<(), AdmissionFault> {
        content.validate()?;
        if self.figure.pose != self.movement.pose {
            return Err(AdmissionFault::MovementTouchdownFigure);
        }
        if content.radius(self.movement.pose).is_none() {
            return Err(AdmissionFault::MissingPose(self.movement.pose));
        }
        super::audio::validate(&self.audio, audio)
    }
}

pub struct Input<'a> {
    pub movement: MovementInputs,
    pub world: &'a super::world::MovementWorld,
    pub suppression: OfferCurrent,
    pub audio: FrameCadence,
    pub graphics_area: Air,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Publication {
    Contact {
        cue: CueId,
        allowance: QueueAllowance,
    },
    Graphics(LandingAtmosphereCleared),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outputs {
    pub movement: player::movement::Outcome,
    pub publications: Vec<Publication>,
}

pub(super) fn advance(
    state: &mut State,
    (content, rules): (&MovementContent, &player::movement::MovementRules),
    audio: &AudioContent,
    input: &Input<'_>,
) -> Result<Outputs, ProductionFault> {
    if input.movement.sprite_before_movement != state.figure.sprite {
        return Err(ProductionFault::Unsupported(
            Unsupported::MovementTouchdownCurrent,
        ));
    }
    let movement = super::systems::FrameWork::movement(
        &mut state.movement,
        content,
        rules,
        super::MovementFrame {
            inputs: input.movement,
            world: input.world,
        },
    )?;
    let figure = Figure {
        pose: state.movement.pose,
        sprite: movement.sprite,
    };
    let permission = input.suppression.permission();
    let offers = movement
        .touchdown_requests
        .iter()
        .map(|request| {
            Offer::produced(*request, permission).ok_or(ProductionFault::Unsupported(
                Unsupported::MovementTouchdownSound(*request),
            ))
        })
        .collect::<Result<Vec<_>, _>>()?;
    super::systems::FrameWork::audio(
        &mut state.audio,
        audio,
        super::AudioFrame {
            offers: &offers,
            cadence: input.audio,
        },
    )?;
    let mut publications: Vec<_> = offers
        .iter()
        .map(|offer| Publication::Contact {
            cue: offer.cue,
            allowance: offer.allowance,
        })
        .collect();
    let cleared = movement
        .touchdown_moves(state.movement.position)
        .landing_atmosphere(input.graphics_area, figure)
        .map_err(|UnsupportedAir| {
            ProductionFault::Unsupported(Unsupported::MovementTouchdownAir)
        })?;
    publications.extend(cleared.map(Publication::Graphics));
    state.figure = figure;
    Ok(Outputs {
        movement,
        publications,
    })
}
