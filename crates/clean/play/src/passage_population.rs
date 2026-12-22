use rooms::doors::{Doors, PassageWork, Report};
use session::modes::WorkStart;
use sound::PopulationSoundOffers;
use types::Position;

use crate::after_door::{ActorsAfterDoor, actors_after_door_report};
use crate::brightening::{BrighteningTurn, admitted_brightening_turns};
use crate::population::{
    OwnerCandidate, PlayerPresence, PopulationOffer, PopulationOpportunity, PopulationTurn,
    PopulationView,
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

impl<A, E> PassageCut<'_, A, E>
where
    A: PopulationTurn,
    E: DoorExport<Inputs = A::Inputs>,
{
    pub fn run(self, mut inputs: A::Inputs) -> PassageOutcome<A, E> {
        let Self {
            doors,
            work,
            fade,
            start,
            population,
            export,
        } = self;
        let offer = |opportunity| PopulationOffer {
            opportunity,
            view: PopulationView {
                start,
                presence: PlayerPresence::Passage,
            },
        };
        let (late_population, early) = if offers_before_export(doors, work, fade) {
            let receipt = population
                .turn(offer(PopulationOpportunity::BeforeExport), &mut inputs)
                .map_err(PassageRefusal::Population)?;
            (None, Some(receipt))
        } else {
            (Some(population), None)
        };
        let exported = export
            .export(doors, fade, &mut inputs)
            .map_err(PassageRefusal::Export)?;
        let late = match (
            late_population,
            actors_after_door_report(doors, E::report(&exported)),
        ) {
            (Some(placed), ActorsAfterDoor::Opportunity) => Some(
                placed
                    .turn(offer(PopulationOpportunity::AfterExport), &mut inputs)
                    .map_err(PassageRefusal::Population)?,
            ),
            (None, _) | (_, ActorsAfterDoor::Held) => None,
        };
        let (early_population, sounds) = early
            .or(late)
            .map(|receipt| (Some(receipt.owner), receipt.sounds))
            .unwrap_or_default();
        Ok(PassageCandidates {
            inputs,
            population: early_population,
            export: exported,
            sounds,
        })
    }
}

fn offers_before_export(doors: &Doors, work: WorkStart, fade: PassageWork) -> bool {
    doors.brightening()
        && admitted_brightening_turns(work, fade).any(|turn| turn == BrighteningTurn::Actors)
}
