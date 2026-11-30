#![cfg(not(doctest))]

mod brain;
mod bursts;
mod clip;
mod contacts;
mod encounter;
mod palette;
mod pictures;
mod ranks;
mod rings;
mod rules;

pub use brain::IntroRequest;
pub use bursts::BurstSize;
pub use contacts::{ReturnDissolve, RoomPlay, ShotCandidate, ShotId, ShotKind};
pub use encounter::{Effects, admit_start, beat};
pub use palette::{FlashContents, FlashRow, ImagePalette};
pub use pictures::{Art, ClipImage, Drawing, pictures};
pub use rings::RingKnockback;
pub use rules::{ContactLine, ContactRules, HitThreshold, Rules, ShakeHold, ShakeTravel};
