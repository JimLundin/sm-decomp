#![cfg(not(doctest))]
//! The screens-explosion model, built from its behaviour spec alone.
//!
//! The station explosion is the cinematic between the escape from Ceres and the flight to
//! Zebes. After nine black frames the scene is prepared, and the station's picture waits in the dark for
//! the music, drifts into view and brightens, and recedes while three bands of bursts cross it.
//! A flash then covers it, the gunship turns and recedes until it disappears, space holds, and
//! the scene dims to black and hands over to the flight to Zebes.
//!
//! The caller carries the scene's State (`types::explosion::ExplosionState`) from frame to
//! frame, and calls `step` once a scene frame with whether the frame finished and whether the
//! music is busy. `step` reports what the scene asks of the other owners and whether the cut
//! publishes a picture: its sprite draws, in the order they draw, or none. `draws` reads the
//! picture a State describes, as it is, on any cut.

mod bursts;
pub mod catalogue;
mod departure;
mod draws;
mod events;
mod frame;
mod opening;
mod owners;
mod plane;
mod rules;
mod sky;
mod station;

pub use bursts::{BurstFrame, burst_frame};
pub use draws::{
    DrawOrigin, DrawSubject, OriginOutsideRows, PiecePlace, PlaneColumn, SceneDraw, ShownRow, draws,
};
pub use events::{MapRegion, MusicDelay, MusicRequest, SceneEvent};
pub use frame::{FrameReport, PublishedPicture, step};
pub use owners::{FrameCompletion, MusicBusy};
pub use rules::Rules;
pub use sky::backdrop_frame;
