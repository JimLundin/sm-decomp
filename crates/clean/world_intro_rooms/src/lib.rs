#![cfg(not(doctest))]
//! The world-intro-rooms model, built from its behaviour spec: the room each of the intro's
//! flashbacks opens for the demo to play in, and where Samus stands in it.
//!
//! The intro names the start; the caller supplies the room's content and carries the grid and
//! Samus (`types::intro_rooms`) from one frame to the next.
//!
//! The calling contract:
//! - When a flashback starts, the caller opens its room ([`show_intro_room`] with
//!   [`RoomCue::Opens`]) and places her ([`place_samus_in_intro_room`]) with that start, both
//!   before the demo's first turn.
//! - On each room turn, and on a cut between turns, the caller gives [`RoomCue::Continues`],
//!   which keeps the room as it is.
//! - When a cut interrupts the start before the first turn, the room is already open and she is
//!   already placed. Resuming that cut, the caller calls neither function with the start again;
//!   the room and her placement carry over as they are.

pub mod catalogue;
pub mod placement;
pub mod room;

pub use placement::place_samus_in_intro_room;
pub use room::{RoomCue, show_intro_room};
