#![cfg(not(doctest))]

pub mod doors;
pub mod intro_rooms;
pub mod landing_load;
pub mod loader;
mod placement;
pub mod shaft_entry;

pub use loader::{NamedStart, RoomLoadProgress, RoomLoadRefusal, RoomLoadRequest};
