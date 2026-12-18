use rooms::doors::{Doors, PassageWork, Report};
use session::modes::WorkStart;
use types::Position;

use crate::after_door::{ActorsAfterDoor, actors_after_door_report};
use crate::brightening::{BrighteningTurn, admitted_brightening_turns};
use crate::population::{
    OwnerCandidate, PlayerPresence, PopulationOffer, PopulationOpportunity, PopulationTurn,
    PopulationView,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DoorExportReceipt<X> {
    pub candidate: X,
    pub report: Report,
}

pub trait DoorExport {
    type Inputs;
    type Candidate;
    type Refusal;

    fn export(
        self,
        doors: &Doors,
        fade: PassageWork,
        inputs: &mut Self::Inputs,
    ) -> Result<DoorExportReceipt<Self::Candidate>, Self::Refusal>;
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
    pub export: DoorExportReceipt<X>,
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

pub struct PassageCut<A, E> {
    pub doors: Doors,
    pub work: WorkStart,
    pub fade: PassageWork,
    pub start: Position,
    pub population: A,
    pub export: E,
}

impl<A, E> PassageCut<A, E>
where
    A: PopulationTurn,
    E: DoorExport<Inputs = A::Inputs>,
{
    pub fn run(self, inputs: A::Inputs) -> PassageOutcome<A, E> {
        // Spec: PassagePopulation.
        let Self {
            doors,
            work,
            fade,
            start,
            population,
            export,
        } = self;
        let mut inputs = inputs;
        let offer = |opportunity| PopulationOffer {
            opportunity,
            view: PopulationView {
                start,
                presence: PlayerPresence::Passage,
            },
        };
        let (late_population, early) = if offers_before_export(&doors, work, fade) {
            let receipt = population
                .turn(offer(PopulationOpportunity::BeforeExport), &mut inputs)
                .map_err(PassageRefusal::Population)?;
            (None, Some(receipt))
        } else {
            (Some(population), None)
        };
        let export = export
            .export(&doors, fade, &mut inputs)
            .map_err(PassageRefusal::Export)?;
        let late = match (
            late_population,
            actors_after_door_report(&doors, &export.report),
        ) {
            (Some(population), ActorsAfterDoor::Opportunity) => Some(
                population
                    .turn(offer(PopulationOpportunity::AfterExport), &mut inputs)
                    .map_err(PassageRefusal::Population)?,
            ),
            (None, _) | (_, ActorsAfterDoor::Held) => None,
        };
        Ok(PassageCandidates {
            inputs,
            population: early.or(late).map(|receipt| receipt.owner),
            export,
        })
    }
}

fn offers_before_export(doors: &Doors, work: WorkStart, fade: PassageWork) -> bool {
    doors.brightening()
        && admitted_brightening_turns(work, fade).any(|turn| turn == BrighteningTurn::Actors)
}
