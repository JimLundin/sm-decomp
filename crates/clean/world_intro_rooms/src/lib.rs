#![cfg(not(doctest))]
//! The world-intro-rooms model, built from its behaviour spec: the room each of the intro's
//! flashbacks opens for the demo to play in, and where Samus stands in it.
//!
//! The intro names the start; the caller supplies the room's content and carries the grid and
//! Samus (`types::intro_rooms`) from one frame to the next. The order that matters: a start
//! opens the room and places Samus before the demo's first turn, so a cut that interrupts the
//! start finds the room already open and her already placed, and keeps both.

pub mod catalogue;
pub mod placement;
pub mod room;

pub use placement::place_samus_in_intro_room;
pub use room::{RoomCue, show_intro_room};
