#![cfg(not(doctest))]

pub mod actor;
pub mod ceres;
mod clearing;
pub mod effect;
mod population;

pub use clearing::Clearing;
pub use population::{
    ActorFamily, ActorSlot, ColourRun, FamiliesAnswer, Population, PopulationEntry,
    PopulationReply, Species,
};
