use rooms::doors::{Doors, PassageWork, Report};
use session::modes::WorkStart;
use sound::PopulationSoundOffers;
use types::Position;

use crate::after_door::{ActorsAfterDoor, actors_after_door_report};
use crate::brightening::{BrighteningTurn, admitted_brightening_turns};
use crate::population::{
    OwnerCandidate, PlayerPresence, PopulationOffer, PopulationOpportunity, PopulationReceipt,
    PopulationTurn, PopulationView,
};

pub trait DoorExport {
    type Inputs;
    type Candidate;
    type Refusal;

    fn export(
        self,
        doors: &Doors,
        fade: PassageWork,
        inputs: &mut Self::Inputs,
    ) -> Result<Self::Candidate, Self::Refusal>;

    fn report(candidate: &Self::Candidate) -> &Report;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PassageRefusal<A, E> {
    Population(A),
    Export(E),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PassageCandidates<I, C, D, X> {
    pub inputs: I,
    pub population: Option<OwnerCandidate<C, D>>,
    pub export: X,
    pub sounds: PopulationSoundOffers,
}

impl<I, C, D, X> PassageCandidates<I, C, D, X> {
    fn from_receipt(inputs: I, export: X, receipt: Option<PopulationReceipt<C, D>>) -> Self {
        match receipt {
            Some(PopulationReceipt {
                owner,
                encounter,
                sounds,
            }) => {
                drop(encounter);
                Self {
                    inputs,
                    population: Some(owner),
                    export,
                    sounds,
                }
            }
            None => Self {
                inputs,
                population: None,
                export,
                sounds: PopulationSoundOffers::default(),
            },
        }
    }
}

pub type PassageOutcome<A, E> = Result<
    PassageCandidates<
        <A as PopulationTurn>::Inputs,
        <A as PopulationTurn>::Candidate,
        <A as PopulationTurn>::Deferred,
        <E as DoorExport>::Candidate,
    >,
    PassageRefusal<<A as PopulationTurn>::Refusal, <E as DoorExport>::Refusal>,
>;

pub struct PassageCut<'a, A, E> {
    pub doors: &'a Doors,
    pub work: WorkStart,
    pub fade: PassageWork,
    pub start: Position,
    pub population: A,
    pub export: E,
}

enum PopulationTiming<A, R> {
    Turned(R),
    Waiting(A),
}

impl<A: PopulationTurn, E: DoorExport<Inputs = A::Inputs>> PassageCut<'_, A, E> {
    pub fn run(self, mut inputs: A::Inputs) -> PassageOutcome<A, E> {
        let Self {
            doors,
            work,
            fade,
            start,
            population,
            export,
        } = self;
        let timing = if has_preexport_offer(doors, work, fade) {
            PopulationTiming::Turned(
                population
                    .turn(
                        passage_offer(PopulationOpportunity::BeforeExport, start),
                        &mut inputs,
                    )
                    .map_err(PassageRefusal::Population)?,
            )
        } else {
            PopulationTiming::Waiting(population)
        };
        let exported = export
            .export(doors, fade, &mut inputs)
            .map_err(PassageRefusal::Export)?;
        let after = actors_after_door_report(doors, E::report(&exported));
        let receipt = match (timing, after) {
            (PopulationTiming::Turned(receipt), _) => Some(receipt),
            (PopulationTiming::Waiting(placed), ActorsAfterDoor::Opportunity) => Some(
                placed
                    .turn(
                        passage_offer(PopulationOpportunity::AfterExport, start),
                        &mut inputs,
                    )
                    .map_err(PassageRefusal::Population)?,
            ),
            (PopulationTiming::Waiting(_), ActorsAfterDoor::Held) => None,
        };
        Ok(PassageCandidates::from_receipt(inputs, exported, receipt))
    }
}

const fn passage_offer(opportunity: PopulationOpportunity, start: Position) -> PopulationOffer {
    PopulationOffer {
        opportunity,
        view: PopulationView {
            start,
            presence: PlayerPresence::Passage,
        },
    }
}

fn has_preexport_offer(doors: &Doors, work: WorkStart, fade: PassageWork) -> bool {
    doors.is_brightening()
        && admitted_brightening_turns(work, fade).any(|turn| turn == BrighteningTurn::Actors)
}
