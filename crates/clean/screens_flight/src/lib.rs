#![cfg(not(doctest))]

mod drawing;
pub mod flight;
mod frame;
mod rules;
mod shows;
mod sprites;
mod stages;

pub use crate::flight::State;
pub use drawing::{Appearance, DRAW_ORDER, DrawnSprite, Landing};
pub use frame::{FlightView, FrameReport, PlaneOverflow, RandomDraws, hands_on, step};
pub use rules::Rules;
pub use stages::MusicQueue;
