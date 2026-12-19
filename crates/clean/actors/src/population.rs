pub mod exchange;
mod supplementary;

pub use exchange::{
    ActorFamily, FamiliesAnswer, FamilyEntry, Population, PopulationEntry, PopulationReply,
    Species, SupplementaryEntry, SupplementaryRefused,
};
pub use supplementary::{SupplementaryActor, SupplementaryActors, SupplementaryTurn};

use crate::ceres::actors::{StationActors, StationProgress};
use crate::ceres::placing::{CeresPlacing, PopulationColourSets, place_population};

#[must_use]
pub fn answer_population(
    population: &Population,
    station: StationProgress,
    held: &mut StationActors,
    ceres_colours: &PopulationColourSets,
) -> CeresPlacing {
    place_population(
        &population.entries_of(ActorFamily::ceres),
        (station, population.random),
        held,
        ceres_colours,
    )
}

pub fn admit_supplementary(
    population: &Population,
) -> Result<SupplementaryActors, SupplementaryRefused> {
    SupplementaryActors::admit(&population.entries_of(ActorFamily::supplementary))
}
