pub mod exchange;
mod supplementary;

pub use exchange::{
    ActorFamily, FamiliesAnswer, FamilyEntry, Population, PopulationEntry, PopulationReply,
    Species, SupplementaryEntry, SupplementaryRefused,
};
pub use supplementary::{SupplementaryActor, SupplementaryActors, SupplementaryTurn};

use sound::Offer;
use types::Hitbox;

use crate::ceres::placing::place_population;
use crate::ceres::{
    ActorsFrame, FrameStart, OwnTurns, PlacedActor, PopulationColourSets, Rules, StationActors,
    StationProgress,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PopulationPlacement {
    pub placed: Vec<PlacedActor>,
    pub station: StationProgress,
    pub answer: FamiliesAnswer,
    pub supplementary: SupplementaryActors,
}

#[must_use]
pub fn answer_population(
    population: &Population,
    station: StationProgress,
    held: &mut StationActors,
    ceres_colours: &PopulationColourSets,
) -> PopulationPlacement {
    let ceres = place_population(
        &population.entries_of(ActorFamily::ceres),
        (station, population.random),
        ceres_colours,
    );
    let (Some(ceres), Ok(supplementary)) = (ceres, admit_supplementary(population)) else {
        return PopulationPlacement {
            placed: Vec::new(),
            station,
            answer: FamiliesAnswer::Unsupported,
            supplementary: SupplementaryActors::empty(),
        };
    };
    *held = ceres.actors;
    PopulationPlacement {
        placed: ceres.placed,
        station: ceres.station,
        answer: FamiliesAnswer::Reply(ceres.reply),
        supplementary,
    }
}

pub fn admit_supplementary(
    population: &Population,
) -> Result<SupplementaryActors, SupplementaryRefused> {
    SupplementaryActors::admit(&population.entries_of(ActorFamily::supplementary))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopulationScope {
    Room,
    RidleyFlyby,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PopulationFrame {
    pub station: ActorsFrame,
    pub supplementary: Option<SupplementaryActors>,
    pub blocking: Vec<Hitbox>,
    pub sounds: Vec<Offer>,
}

pub fn take_population_turn(
    (station, supplementary): (&mut StationActors, &SupplementaryActors),
    (start, scope): (&FrameStart, PopulationScope),
    own: &mut impl OwnTurns,
    (next_random, rules): (impl FnOnce(u16) -> u16, &Rules),
) -> PopulationFrame {
    let station = station.take_turns(start, own, (next_random, rules));
    let mut blocking = station.blocking.clone();
    let mut sounds = Vec::new();
    let supplementary = match scope {
        PopulationScope::Room => {
            let turn = supplementary.turn(start.presence);
            blocking.extend(turn.blocking);
            sounds = turn.deferred;
            Some(turn.candidate)
        }
        PopulationScope::RidleyFlyby => None,
    };
    PopulationFrame {
        station,
        supplementary,
        blocking,
        sounds,
    }
}
