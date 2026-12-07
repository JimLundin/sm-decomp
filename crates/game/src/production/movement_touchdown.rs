use super::audio::Content as AudioContent;
use super::{AdmissionFault, MovementContent, MovementInputs, ProductionFault, Unsupported};
use player::appearance::{Air, AppearanceMoves, Figure, LandingAtmosphereCleared, UnsupportedAir};
use serde::{Deserialize, Serialize};
use sound::frame::FrameCadence;
use sound::{CueId, Offer, OfferCurrent, QueueAllowance};
use types::{Pair, Parts};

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
    pub world: super::world::Admitted<'a>,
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
    content: &MovementContent,
    audio: &AudioContent,
    rules: &player::movement::MovementRules,
    input: &Input<'_>,
) -> Result<Outputs, ProductionFault> {
    if input.movement.sprite_before_movement != state.figure.sprite {
        return Err(ProductionFault::Unsupported(
            Unsupported::MovementTouchdownCurrent,
        ));
    }
    let movement = super::movement::advance_scoped(
        &mut state.movement,
        content,
        rules,
        &input.movement,
        &input.world,
    )?
    .map_err(ProductionFault::Movement)?;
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
    super::audio::play(&mut state.audio, audio, &offers, input.audio);
    let mut publications: Vec<_> = offers
        .iter()
        .map(|offer| Publication::Contact {
            cue: offer.cue,
            allowance: offer.allowance,
        })
        .collect();
    let moves = AppearanceMoves::Moved {
        pose_change: movement.pose_change.map(|pose| Figure {
            pose,
            sprite: movement.sprite,
        }),
        centre: Pair {
            x: state.movement.position.x.pixel(),
            y: state.movement.position.y.pixel(),
        },
        touchdown: movement.touchdown_graphics,
    };
    let cleared = moves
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
