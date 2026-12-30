use rooms::doors::{Doors, PassageWork, Report};
use session::modes::WorkStart;
use sound::PopulationSoundOffers;
use types::Position;

use crate::after_door::{ActorsAfterDoor, actors_after_door};
use crate::brightening::{BrighteningTurn, admitted_brightening_turns};
use crate::population::{
    OwnerCandidate, PlayerPresence, PopulationOffer, PopulationOpportunity, PopulationReceipt,
    PopulationView,
};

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

impl<A, E> PassageCut<'_, A, E> {
    pub fn run<I, C, D, X: AsRef<Report>, AR, ER>(
        self,
        mut inputs: I,
    ) -> Result<PassageCandidates<I, C, D, X>, PassageRefusal<AR, ER>>
    where
        A: FnOnce(PopulationOffer, &mut I) -> Result<PopulationReceipt<C, D>, AR>,
        E: FnOnce(&Doors, PassageWork, &mut I) -> Result<X, ER>,
    {
        let timing = if has_preexport_offer(self.doors, self.work, self.fade) {
            PopulationTiming::Turned(
                (self.population)(
                    passage_offer(PopulationOpportunity::BeforeExport, self.start),
                    &mut inputs,
                )
                .map_err(PassageRefusal::Population)?,
            )
        } else {
            PopulationTiming::Waiting(self.population)
        };
        let exported =
            (self.export)(self.doors, self.fade, &mut inputs).map_err(PassageRefusal::Export)?;
        let after = actors_after_door(self.doors, exported.as_ref());
        let receipt = match (timing, after) {
            (PopulationTiming::Turned(receipt), _) => Some(receipt),
            (PopulationTiming::Waiting(placed), ActorsAfterDoor::Opportunity) => Some(
                placed(
                    passage_offer(PopulationOpportunity::AfterExport, self.start),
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
