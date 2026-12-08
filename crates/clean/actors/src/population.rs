pub mod exchange;

pub use exchange::{
    ActorFamily, ColourRun, FamiliesAnswer, FamilyEntry, Population, PopulationEntry,
    PopulationReply, Species,
};

use crate::ceres::actors::StationActors;
use crate::ceres::placing::{CeresPlacing, PopulationColourSets, place_population};

/// The population given: the old room's actors all go as it is given (`ActorsLeave`), then
/// each family places its own entries, in the population's order.
#[must_use]
pub fn answer_population(
    population: &Population,
    held: &mut StationActors,
    ceres_colours: &PopulationColourSets,
) -> CeresPlacing {
    held.leave();
    place_population(
        &population.entries_of(ActorFamily::ceres),
        population.station,
        population.random,
        held,
        ceres_colours,
    )
}
