#![cfg(not(doctest))]

pub mod intro_rooms;
pub mod placement;
pub mod room;

pub use placement::place_samus_in_intro_room;
pub use room::{RoomCue, show_intro_room};
