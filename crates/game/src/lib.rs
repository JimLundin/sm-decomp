#![deny(clippy::float_arithmetic)]

pub mod commit;
mod content;
pub mod enemy_interactions_bridge;
pub mod exact;
pub mod intent;
pub mod production;
pub mod samus_appearance_bridge;
pub mod state;
pub mod weapons_projectiles_bridge;
mod world;
pub use world::World;
