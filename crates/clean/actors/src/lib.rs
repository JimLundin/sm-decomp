#![cfg(not(doctest))]

pub mod bosses;
pub mod clock;
mod colour;
pub mod door;
pub mod effect;
pub mod passage_fade;
pub mod population;
pub mod shaft;
pub mod shutter;
pub mod slots;
pub mod vent;
pub mod warning;

pub use colour::ColourRun;

pub use population::{
    ActorFamily, FamiliesAnswer, Population, PopulationEntry, PopulationFrame, PopulationPlacement,
    PopulationReply, PopulationScope, Species, SupplementaryActor, SupplementaryActors,
    SupplementaryEntry, SupplementaryTurn, answer_population, take_population_turn,
};
