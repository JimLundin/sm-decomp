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

    fn turn(self, encounter: &PopulationEncounter) -> Result<Self::Candidate, Self::Refusal>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunningRefusal<A, P> {
    Population(A),
    Player(P),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunningCandidates<I, C, D, R> {
    pub inputs: I,
    pub population: Option<OwnerCandidate<C, D>>,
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
    pub fn run(self, inputs: A::Inputs) -> RunningOutcome<A, P> {
        // Spec: RunningPopulation.
        let mut inputs = inputs;
        let offer = PopulationOffer {
            opportunity: PopulationOpportunity::BeforePlayer,
            view: PopulationView {
                start: self.start,
                presence: PlayerPresence::Ordinary(self.contact_geometry),
            },
        };
        let receipt = match self.population {
            ScheduledTurn::Admitted(population) => Some(
                population
                    .turn(offer, &mut inputs)
                    .map_err(RunningRefusal::Population)?,
            ),
            ScheduledTurn::Held => None,
        };
        let (population, encounter) = match receipt {
            Some(receipt) => (Some(receipt.owner), receipt.encounter),
            None => (None, PopulationEncounter::QUIET),
        };
        let player = match self.player {
            ScheduledTurn::Admitted(player) => {
                Some(player.turn(&encounter).map_err(RunningRefusal::Player)?)
            }
            ScheduledTurn::Held => None,
        };
        Ok(RunningCandidates {
            inputs,
            population,
            player,
        })
    }
}
