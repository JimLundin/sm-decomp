#![deny(clippy::float_arithmetic)]

pub mod commit;
pub mod content;
pub mod exact;
pub mod production;
pub mod sprite_requests;
pub mod state;
pub mod weapons_projectiles_bridge;
mod world;
pub use world::{IntroState, ModeState, State, VideoState};
