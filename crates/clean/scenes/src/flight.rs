mod drawing;
mod frame;
mod sprites;
mod stages;
pub mod state;

pub use crate::fade_rhythm::Rules;
pub use crate::flight::state::State;
pub use drawing::{Appearance, DRAW_ORDER, DrawnSprite};
pub use frame::{
    Completion, Flight, FlightReport, FlightView, PlaneOverflow, RandomDraws, hands_on,
};
