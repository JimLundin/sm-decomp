pub mod contact;
pub mod entry;
pub mod exchange;
pub mod inputs;
pub mod placing;
pub mod roster;
pub mod rules;
pub mod stage;
mod supplementary;

pub use exchange::{
    ActorFamily, FamiliesAnswer, Population, PopulationEntry, PopulationReply, Species,
    SupplementaryEntry,
};
pub use supplementary::{SupplementaryActor, SupplementaryActors, SupplementaryTurn};

use sound::Offer;
use types::Hitbox;

use crate::population::placing::place_population;
use crate::population::placing::{PlacedActor, PopulationColourSets};
use crate::population::roster::{
    ActorsFrame, FrameStart, OwnTurns, StationActors, StationProgress,
};
use crate::population::rules::Rules;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PopulationPlacement {
    pub actors: StationActors,
    pub supplementary: SupplementaryActors,
    pub placed: Vec<PlacedActor>,
    pub station: StationProgress,
}

#[must_use]
pub fn answer_population(
    population: &Population,
    station: StationProgress,
    ceres_colours: &PopulationColourSets,
) -> Option<(PopulationPlacement, PopulationReply)> {
    let entries = population
        .entries_of(ActorFamily::ceres)
        .collect::<Vec<_>>();
    let ceres = place_population(&entries, (station, population.random), ceres_colours)?;
    let supplementary =
        SupplementaryActors::admit(population.entries_of(ActorFamily::supplementary)).ok()?;
    let placement = PopulationPlacement {
        actors: ceres.actors,
        supplementary,
        placed: ceres.placed,
        station: ceres.station,
    };
    Some((placement, ceres.reply))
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
    let (supplementary, sounds) = match scope {
        PopulationScope::Room => {
            let turn = supplementary.turn(start.presence);
            blocking.extend(turn.blocking);
            (Some(turn.candidate), turn.deferred)
        }
        PopulationScope::RidleyFlyby => (None, Vec::new()),
    };
    PopulationFrame {
        station,
        supplementary,
        blocking,
        sounds,
    }
}
