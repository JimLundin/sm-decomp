#![deny(clippy::float_arithmetic)]

pub mod commit;
pub mod content;
pub mod exact;
pub mod intent;
pub mod production;
pub mod samus_appearance_bridge;
pub mod state;
pub mod weapons_projectiles_bridge;
mod world;
pub use world::{IntroState, ModeState, State, VideoState};
