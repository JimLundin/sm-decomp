//! An ordinary Movement opportunity with its reached Contact and graphics consumers.

use super::audio::Content as AudioContent;
use super::sender::OfferCurrent;
use super::{AdmissionFault, MovementContent, MovementInputs, ProductionFault, Unsupported};
use audio_transport::frame::FrameCadence;
use audio_transport::{CueId, QueueAllowance};
use samus_appearance::{Air, Figure, HerMoves, LandingAtmosphereCleared, UnsupportedAir};
use serde::{Deserialize, Serialize};
use types::{Pair, Parts};

/// Complete movement, the preceding selected figure and the audio transport its offer reaches.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct State {
    /// Actual carried movement state.
    pub movement: samus_movement::Samus,
    /// Figure held before the next ordinary update.
    pub figure: samus_appearance::Figure,
    /// The complete audio transport, whose Contact queue takes the touchdown offer.
    pub audio: Box<audio_transport::State>,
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

/// Current inputs supplied by an ordinary caller at the producer and consumer opportunities.
pub struct Input<'a> {
    /// Current movement stimuli. The playing sprite must agree with the carried figure.
    pub movement: MovementInputs,
    /// Terrain and current eligible solid actors in selection order.
    pub world: super::world::Admitted<'a>,
    /// Transport suppression owners when Movement offers its sound.
    pub suppression: OfferCurrent,
    /// The frame's audio cadence after Movement's offers, borrowed from the platform.
    pub audio: FrameCadence,
    /// The room's air, independently admitted, which the touchdown's graphics opportunity reads.
    pub graphics_area: Air,
}

/// Actual ordered consumption of Movement's touchdown publications.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Publication {
    /// A typed offer reached the Contact queue, even if transport suppressed it.
    Contact {
        /// The cue offered to Contact.
        cue: CueId,
        /// Actual producer allowance used by the sender.
        allowance: QueueAllowance,
    },
    /// Appearance reported the landing atmosphere cleared, with the selected figure.
    Graphics(LandingAtmosphereCleared),
}

/// Complete Movement output and the ordered consumer calls.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outputs {
    /// Every ordinary Movement receipt.
    pub movement: samus_movement::Outcome,
    /// Consumer calls in the order they were completed.
    pub publications: Vec<Publication>,
}

pub(super) fn advance(
    state: &mut State,
    content: &MovementContent,
    audio: &AudioContent,
    rules: &samus_movement::Rules,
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
    let offers = movement
        .touchdown_requests
        .iter()
        .map(|request| super::sender::offer_touchdown(*request, input.suppression))
        .collect::<Result<Vec<_>, _>>()?;
    super::audio::play(&mut state.audio, audio, &offers, input.audio);
    let mut publications: Vec<_> = offers
        .iter()
        .map(|offer| Publication::Contact {
            cue: offer.cue,
            allowance: offer.allowance,
        })
        .collect();
    let moves = HerMoves::Moved {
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
