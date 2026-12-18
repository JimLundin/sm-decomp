use super::audio::Content as AudioContent;
use super::{AdvanceInput, Borrowed, MovementFrame, MovementInputs, ProductionFault, Unsupported};
use player::appearance::{Air, AppearanceMoves, Figure, LandingAtmosphereCleared, UnsupportedAir};
use sound::frame::FrameCadence;
use sound::{CueId, Offer, OfferCurrent, QueueAllowance};
use types::SoundRequest;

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
        Self {
            borrowed: Borrowed {
                touchdown: Some(input),
                ..Borrowed::default()
            },
        }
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
    let publication = play::TouchdownPublication {
        requests: &movement.touchdown_requests,
        moves: movement.touchdown_moves(samus.position),
        completed: figure,
    };
    let mut visits = TouchdownPublications {
        audio,
        content,
        input,
        publications: Vec::new(),
    };
    publication.publish(&mut visits)?;
    *previous = figure;
    Ok(visits.publications)
}

struct TouchdownPublications<'a> {
    audio: &'a mut sound::State,
    content: &'a AudioContent,
    input: Input<'a>,
    publications: Vec<Publication>,
}

impl play::TouchdownReceivers for TouchdownPublications<'_> {
    type Refusal = ProductionFault;

    fn contact(&mut self, requests: &[SoundRequest]) -> Result<(), Self::Refusal> {
        let input = self.input;
        let permission = input.suppression.permission();
        let offers = requests
            .iter()
            .map(|request| {
                Offer::produced(*request, permission).ok_or(ProductionFault::Unsupported(
                    Unsupported::MovementTouchdownSound(*request),
                ))
            })
            .collect::<Result<Vec<_>, _>>()?;
        super::audio::play(self.audio, self.content, &offers, input.audio);
        self.publications
            .extend(offers.into_iter().map(|offer| Publication::Contact {
                cue: offer.cue,
                allowance: offer.allowance,
            }));
        Ok(())
    }

    fn landing_graphics(
        &mut self,
        moves: AppearanceMoves,
        completed: Figure,
    ) -> Result<(), Self::Refusal> {
        let cleared = moves
            .landing_atmosphere(self.input.graphics_area, completed)
            .map_err(|UnsupportedAir| {
                ProductionFault::Unsupported(Unsupported::MovementTouchdownAir)
            })?;
        self.publications.extend(cleared.map(Publication::Graphics));
        Ok(())
    }
}
