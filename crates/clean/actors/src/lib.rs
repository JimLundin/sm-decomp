#![cfg(not(doctest))]

pub mod actor;
pub mod ceres;
mod colour;
pub mod effect;
mod population;
pub mod shutter;
pub mod slots;

pub use colour::ColourRun;

pub use population::{
    ActorFamily, FamiliesAnswer, Population, PopulationEntry, PopulationFrame, PopulationPlacement,
    PopulationReply, PopulationScope, Species, SupplementaryActor, SupplementaryActors,
    SupplementaryEntry, SupplementaryTurn, answer_population, take_population_turn,
};
