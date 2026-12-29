use super::audio;
use super::{
    AdvanceInput, Borrowed, MovementAudioWork, MovementFrame, MovementInputs, ProductionFault,
    Unsupported,
};
use player::appearance::{Air, AppearanceMoves, Figure, LandingAtmosphereCleared, UnsupportedAir};
use sound::frame::FrameCadence;
use sound::{EffectOffer, EffectOfferResult, EffectServiceResult, EffectWork, OfferCurrent};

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
                movement_audio: MovementAudioWork::Touchdown(input),
                ..Borrowed::default()
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Publication {
    Effect(EffectOfferResult),
    Graphics(LandingAtmosphereCleared),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Publications {
    pub ordered: Vec<Publication>,
    pub service: EffectServiceResult,
}

pub(super) fn publish(
    (samus, previous): (&player::movement::Samus, &mut Figure),
    movement: &player::movement::Outcome,
    (audio, content): (&mut sound::State, &audio::Content),
    input: Input<'_>,
) -> Result<Publications, ProductionFault> {
    let figure = Figure {
        pose: samus.pose,
        sprite: movement.sprite,
    };
    let publication = play::TouchdownPublication {
        offers: movement.touchdown_requests.clone(),
        moves: movement.touchdown_moves(samus.position),
        completed: figure,
    };
    let mut visits = TouchdownPublications {
        audio,
        content,
        input: TouchdownOutputInput {
            suppression: input.suppression,
            cadence: input.audio,
            graphics_area: input.graphics_area,
        },
        publications: Publications::default(),
    };
    publication.publish(&mut visits)?;
    *previous = figure;
    Ok(visits.publications)
}

#[derive(Clone, Copy)]
struct TouchdownOutputInput {
    suppression: OfferCurrent,
    cadence: FrameCadence,
    graphics_area: Air,
}

struct TouchdownPublications<'a> {
    audio: &'a mut sound::State,
    content: &'a audio::Content,
    input: TouchdownOutputInput,
    publications: Publications,
}

impl play::TouchdownReceivers for TouchdownPublications<'_> {
    type Refusal = ProductionFault;

    fn contact(&mut self, offers: &[EffectOffer]) -> Result<(), Self::Refusal> {
        let input = self.input;
        let work: Vec<EffectWork> = offers
            .iter()
            .map(|&offer| EffectWork::SampledOffer {
                offer,
                current: input.suppression,
            })
            .collect();
        let report = super::audio::play(self.audio, self.content, &work, input.cadence)?;
        self.publications.service = report.service;
        self.publications
            .ordered
            .extend(report.offers.into_iter().map(Publication::Effect));
        Ok(())
    }

    fn landing_graphics(
        &mut self,
        moves: AppearanceMoves,
        completed: Figure,
    ) -> Result<(), Self::Refusal> {
        let cleared = moves
            .landing_atmosphere(self.input.graphics_area, completed)
            .map_err(unsupported_air)?;
        self.publications
            .ordered
            .extend(cleared.map(Publication::Graphics));
        Ok(())
    }
}

const fn unsupported_air(UnsupportedAir: UnsupportedAir) -> ProductionFault {
    ProductionFault::Unsupported(Unsupported::MovementTouchdownAir)
}
