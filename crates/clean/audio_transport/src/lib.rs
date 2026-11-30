#![cfg(not(doctest))]
pub use types::audio::CueAllowance as QueueAllowance;
pub use types::audio::*;
mod effects;
pub mod frame;
mod music;
mod sender;
pub use music::ramp_from;
pub use sender::{Offer, offer, serve};
