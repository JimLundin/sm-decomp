#![cfg(not(doctest))]
pub mod audio;
pub mod pitch;
pub use crate::audio::CueAllowance as QueueAllowance;
pub use crate::audio::*;
mod effects;
pub mod frame;
mod music;
mod sender;
pub use music::ramp_from;
pub use sender::{Offer, offer, serve};
