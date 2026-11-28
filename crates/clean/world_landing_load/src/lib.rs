#![cfg(not(doctest))]
//! The Landing Site load that follows the flight to Zebes, from the pending destination to the
//! point where the load is ready for its tilemaps.
//!
//! The load answers three receipts: a work opening from the scheduler ([`open`]), bytes the
//! platform accepted of the upload in progress ([`accept`]) and that upload drained
//! ([`drain`]). Its State is [`types::landing_load::LandingLoadState`]; the caller carries it
//! between receipts and may save and restore it at any cut.

pub mod catalogue;
pub mod content;
pub mod load;
pub mod rules;

pub use content::{FillTile, LandingContent};
pub use load::{Opening, Progress, Unsupported, accept, drain, open};
pub use rules::{Rules, Run};
