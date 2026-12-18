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
    ActorFamily, FamiliesAnswer, FamilyEntry, Population, PopulationEntry, PopulationReply,
    Species, answer_population,
};
