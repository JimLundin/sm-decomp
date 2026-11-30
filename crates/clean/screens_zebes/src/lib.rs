#![cfg(not(doctest))]

mod approach;
mod caption;
mod flight;
mod handoff;
mod hold;
pub mod plane;
pub mod report;
mod reveal;
pub mod rules;
mod slide;

pub use flight::{FrameAdvance, step};
pub use plane::{PlaneMatrix, PlaneTransform};
pub use report::{
    BeginLandingSiteLoad, ColourEffectRequest, FrameReport, Handoff, PublishedPicture, Requests,
    RestoreFullEnergy, SpriteDraw, StartingPalette,
};
pub use rules::Rules;
