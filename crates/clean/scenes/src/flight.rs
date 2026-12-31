mod drawing;
mod entry;
mod frame;
mod sprites;
mod stages;
pub use stages::FlightPictureRequest;
pub mod state;

pub use crate::CINEMATIC_SPRITE_WINDOW;
pub use crate::fade_rhythm::Rules;
pub use crate::flight::state::State;
pub use drawing::{Appearance, DRAW_ORDER, DrawnSprite};
pub use entry::HandOn;
pub use frame::{
    Completion, Flight, FlightReport, FlightView, PlaneOverflow, RandomDraws, hands_on,
};
