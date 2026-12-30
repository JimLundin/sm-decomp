use super::audio;
use super::{Borrowed, FrameInput, MovementAudioWork, MovementFrame, ProductionFault, Unsupported};
use player::appearance::{Air, AppearanceMoves, Figure, LandingAtmosphereCleared, UnsupportedAir};
use sound::frame::FrameCadence;
use sound::{EffectOffer, EffectOfferResult, EffectServiceResult, EffectWork, OfferCurrent};

#[derive(Clone, Copy, Debug)]
pub struct Input<'a> {
    pub movement: MovementFrame<'a>,
    pub suppression: OfferCurrent,
    pub audio: FrameCadence,
    pub graphics_area: Air,
}

impl<'a> From<Input<'a>> for FrameInput<'a> {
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

impl Publications {
    fn record(&mut self, report: sound::frame::AudioFrameReport) {
        self.service = report.service;
        self.ordered
            .extend(report.offers.into_iter().map(Publication::Effect));
    }
}

pub(super) struct Owners<'a> {
    pub samus: &'a player::movement::Samus,
    pub audio: &'a mut sound::State,
    pub content: &'a audio::Content,
}

pub(super) fn publish(
    Owners {
        samus,
        audio,
        content,
    }: Owners<'_>,
    movement: &player::movement::Outcome,
    input: Input<'_>,
) -> Result<Touchdown, ProductionFault> {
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
    Ok(Touchdown {
        publications: visits.publications,
        figure,
    })
}

pub(super) struct Touchdown {
    pub publications: Publications,
    pub figure: Figure,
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
        self.publications.record(report);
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

const fn unsupported_air(_: UnsupportedAir) -> ProductionFault {
    ProductionFault::Unsupported(Unsupported::MovementTouchdownAir)
}
