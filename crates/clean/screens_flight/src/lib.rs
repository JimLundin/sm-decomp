#![cfg(not(doctest))]

mod drawing;
mod frame;
mod plane;
mod rules;
mod sprites;
mod stages;

pub use drawing::{Appearance, DRAW_ORDER, DrawnSprite, Landing};
pub use frame::{FrameReport, RandomDraws, hands_on, step};
pub use plane::{PlaneTransform, transform};
pub use rules::Rules;
pub use stages::MusicQueue;
pub use types::flight::State;
