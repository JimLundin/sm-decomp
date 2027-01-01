#![cfg(not(doctest))]

pub mod bosses;
pub mod clock;
pub mod colour;
pub mod door;
pub mod effect;
pub mod passage_fade;
pub mod population;
pub mod refusal;
pub mod shaft;
pub mod shutter;
pub mod slots;
pub mod vent;
pub mod warning;

pub use colour::ColourRun;

pub use population::exchange::{
    ActorFamily, Population, PopulationEntry, PopulationReply, Species,
};
pub use population::participation::{
    DoorContactReceipt, DoorParticipationPolicy, DoorParticipationRefusal, PopulationSelection,
};
pub use population::placing::{PopulationAnswer, PopulationPlacement, answer_population};
pub use population::supplementary::{SupplementaryActor, SupplementaryActors, SupplementaryTurn};
pub use population::{PopulationFrame, PopulationScope, ScopedFrameStart, take_population_turn};
