use crate::room_sound::RoomSound;
use sound::{EffectBatch, EffectRefusal};
use types::Position;

use crate::population::{
    ContactGeometry, OwnerCandidate, PlayerPresence, PopulationEncounter, PopulationOffer,
    PopulationOpportunity, PopulationTurn, PopulationView,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScheduledTurn<T> {
    Admitted(T),
    Held,
}

pub trait EncounteredPlayerTurn {
    type Candidate;
    type Refusal;

    fn turn(
        self,
        encounter: &PopulationEncounter,
        sound: &mut EffectBatch,
    ) -> Result<Self::Candidate, Self::Refusal>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunningRefusal<A, P> {
    Population(A),
    Player(P),
    Sound(EffectRefusal),
}

#[derive(Debug, PartialEq, Eq)]
pub struct RunningCandidates<I, C, D, R> {
    pub inputs: I,
    pub population: Option<OwnerCandidate<C, D>>,
    pub encounter: PopulationEncounter,
    pub player: Option<R>,
}

pub type RunningOutcome<A, P> = Result<
    RunningCandidates<
        <A as PopulationTurn>::Inputs,
        <A as PopulationTurn>::Candidate,
        <A as PopulationTurn>::Deferred,
        <P as EncounteredPlayerTurn>::Candidate,
    >,
    RunningRefusal<<A as PopulationTurn>::Refusal, <P as EncounteredPlayerTurn>::Refusal>,
>;

struct Populated<C, D> {
    owner: Option<OwnerCandidate<C, D>>,
    encounter: PopulationEncounter,
}

pub struct RunningCut<A, P> {
    pub population: ScheduledTurn<A>,
    pub player: ScheduledTurn<P>,
    pub start: Position,
    pub contact_geometry: ContactGeometry,
}

impl<A: PopulationTurn, P: EncounteredPlayerTurn> RunningCut<A, P> {
    pub fn run(self, mut inputs: A::Inputs, sound: &mut RoomSound) -> RunningOutcome<A, P> {
        let offer = running_offer(self.start, self.contact_geometry);
        let populated = match self.population {
            ScheduledTurn::Admitted(population) => {
                let receipt = population
                    .turn(offer, &mut inputs)
                    .map_err(RunningRefusal::Population)?;
                sound
                    .population(receipt.sounds)
                    .map_err(RunningRefusal::Sound)?;
                Populated {
                    owner: Some(receipt.owner),
                    encounter: receipt.encounter,
                }
            }
            ScheduledTurn::Held => Populated {
                owner: None,
                encounter: PopulationEncounter::QUIET,
            },
        };
        let player = match self.player {
            ScheduledTurn::Admitted(player) => Some(
                player
                    .turn(&populated.encounter, sound.player())
                    .map_err(RunningRefusal::Player)?,
            ),
            ScheduledTurn::Held => None,
        };
        Ok(RunningCandidates {
            inputs,
            population: populated.owner,
            encounter: populated.encounter,
            player,
        })
    }
}

const fn running_offer(start: Position, contact_geometry: ContactGeometry) -> PopulationOffer {
    PopulationOffer {
        opportunity: PopulationOpportunity::BeforePlayer,
        view: PopulationView {
            start,
            presence: PlayerPresence::Ordinary(contact_geometry),
        },
    }
}
