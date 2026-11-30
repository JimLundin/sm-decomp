#![cfg(not(doctest))]

mod brain;
mod bursts;
mod clip;
mod contacts;
mod encounter;
mod pictures;
mod ranks;
mod rings;
mod rules;

pub use brain::{HurtColours, IntroRequest};
pub use contacts::{ReturnDissolve, RoomPlay, ShotCandidate, ShotId, ShotKind};
pub use encounter::{Effects, admit_start, beat};
pub use pictures::{Art, ClipImage, Drawing, ImagePalette, pictures};
pub use rings::RingKnockback;
pub use rules::{ContactLine, ContactRules, HitThreshold, Rules, ShakeHold, ShakeTravel};
