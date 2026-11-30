#![cfg(not(doctest))]
pub use types::audio::*;
pub use types::cue::{Allowance, CueKey, Offer};
mod effects;
pub mod frame;
mod music;
mod sender;
pub use music::ramp_from;
pub use sender::{Offered, offer, serve};
