#![cfg(not(doctest))]

mod approach;
mod caption;
mod flight;
mod handoff;
mod hold;
pub mod report;
mod reveal;
pub mod rules;
mod slide;
mod state;

pub use flight::{FrameAdvance, step};
pub use report::{
    BeginLandingSiteLoad, ColourEffectRequest, FrameReport, Handoff, PublishedPicture, Requests,
    RestoreFullEnergy, SpriteDraw, StartingPalette,
};
pub use rules::Rules;
pub use state::{
    Brightness, CaptionAge, FadeWait, FlightView, HoldFrames, LitLevel, MosaicWidth, PictureMotion,
    PlacedPictures, QuarterBeat, ScenePicture, UpwardSpeed, ZebesStage, ZebesState,
};
