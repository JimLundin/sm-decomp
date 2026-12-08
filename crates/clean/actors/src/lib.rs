#![cfg(not(doctest))]

pub mod actor;
pub mod ceres;
pub mod effect;
mod population;

pub use population::{
    ActorFamily, ColourRun, FamiliesAnswer, FamilyEntry, Population, PopulationEntry,
    PopulationReply, Species, answer_population,
};
