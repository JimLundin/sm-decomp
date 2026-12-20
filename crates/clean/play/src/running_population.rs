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
        sound: Option<&mut EffectBatch>,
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

pub struct RunningCut<A, P> {
    pub population: ScheduledTurn<A>,
    pub player: ScheduledTurn<P>,
    pub start: Position,
    pub contact_geometry: ContactGeometry,
}

impl<A: PopulationTurn, P: EncounteredPlayerTurn> RunningCut<A, P> {
    /// The caller discards its staged sound if this turn refuses.
    pub fn run(
        self,
        mut inputs: A::Inputs,
        mut sound: Option<&mut RoomSound>,
    ) -> RunningOutcome<A, P> {
        let offer = PopulationOffer {
            opportunity: PopulationOpportunity::BeforePlayer,
            view: PopulationView {
                start: self.start,
                presence: PlayerPresence::Ordinary(self.contact_geometry),
            },
        };
        let (population, encounter) = match self.population {
            ScheduledTurn::Admitted(population) => {
                let receipt = population
                    .turn(offer, &mut inputs)
                    .map_err(RunningRefusal::Population)?;
                if let Some(sound) = &mut sound {
                    sound
                        .population(receipt.sounds)
                        .map_err(RunningRefusal::Sound)?;
                }
                (Some(receipt.owner), receipt.encounter)
            }
            ScheduledTurn::Held => (None, PopulationEncounter::QUIET),
        };
        let player = match self.player {
            ScheduledTurn::Admitted(player) => Some(
                player
                    .turn(&encounter, sound.map(RoomSound::player))
                    .map_err(RunningRefusal::Player)?,
            ),
            ScheduledTurn::Held => None,
        };
        Ok(RunningCandidates {
            inputs,
            population,
            encounter,
            player,
        })
    }
}
