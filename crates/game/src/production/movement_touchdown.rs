use super::audio::Content as AudioContent;
use super::{
    AdvanceInput, Borrowed, FrameInput, MovementFrame, MovementInputs, ProductionFault, Unsupported,
};
use player::appearance::{Air, Figure, LandingAtmosphereCleared, UnsupportedAir};
use sound::frame::FrameCadence;
use sound::{CueId, Offer, OfferCurrent, QueueAllowance};

#[derive(Clone, Copy, Debug)]
pub struct Input<'a> {
    pub movement: MovementInputs,
    pub world: &'a super::world::MovementWorld,
    pub suppression: OfferCurrent,
    pub audio: FrameCadence,
    pub graphics_area: Air,
}

impl<'a> Input<'a> {
    pub(super) const fn movement_frame(self) -> MovementFrame<'a> {
        MovementFrame {
            inputs: self.movement,
            world: self.world,
        }
    }
}

impl<'a> From<Input<'a>> for AdvanceInput<'a> {
    fn from(input: Input<'a>) -> Self {
        Self::Systems(FrameInput {
            borrowed: Borrowed {
                touchdown: Some(input),
                ..Borrowed::default()
            },
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Publication {
    Contact {
        cue: CueId,
        allowance: QueueAllowance,
    },
    Graphics(LandingAtmosphereCleared),
}

pub(super) fn publish(
    (samus, previous): (&player::movement::Samus, &mut Figure),
    movement: &player::movement::Outcome,
    (audio, content): (&mut sound::State, &AudioContent),
    input: Input<'_>,
) -> Result<Vec<Publication>, ProductionFault> {
    let figure = Figure {
        pose: samus.pose,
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
    super::audio::play(audio, content, &offers, input.audio);
    let mut publications: Vec<_> = offers
        .iter()
        .map(|offer| Publication::Contact {
            cue: offer.cue,
            allowance: offer.allowance,
        })
        .collect();
    let cleared = movement
        .touchdown_moves(samus.position)
        .landing_atmosphere(input.graphics_area, figure)
        .map_err(|UnsupportedAir| {
            ProductionFault::Unsupported(Unsupported::MovementTouchdownAir)
        })?;
    publications.extend(cleared.map(Publication::Graphics));
    *previous = figure;
    Ok(publications)
}
