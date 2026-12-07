#![cfg(not(doctest))]
pub mod audio;
pub mod pitch;
pub use crate::audio::CueAllowance as QueueAllowance;
pub use crate::audio::*;
mod admission;
mod effects;
pub mod frame;
mod music;
mod sender;
pub use admission::{Admission, Inadmissible};
pub use music::ramp_from;
pub use sender::{
    DemoPlayback, ExplosionSuppression, Offer, OfferCurrent, RUMBLE_ALLOWANCE, RumbleSender,
    RumbleTurn, Sounds, offer, serve,
};
