use crate::clip;
use crate::discovery::state::Pulse;

use crate::discovery::scene::{PictureShow, SpriteRef};

#[must_use]
pub fn advanced(pulse: Pulse, cycle: &PictureShow) -> Pulse {
    let cursor = match pulse {
        Pulse::Unseen => {
            let Some(cursor) = clip::begun(cycle) else {
                return Pulse::Unseen;
            };
            cursor
        }
        Pulse::Showing(cursor) => clip::advanced(cursor, cycle),
    };
    Pulse::Showing(cursor)
}

#[must_use]
pub fn at_age(cycle: &PictureShow, age: u16) -> Option<Pulse> {
    clip::at_age(cycle, age).map(Pulse::Showing)
}

#[must_use]
pub fn age(pulse: Pulse, cycle: &PictureShow) -> Option<u16> {
    match pulse {
        Pulse::Unseen => None,
        Pulse::Showing(cursor) => clip::age(cursor, cycle),
    }
}

#[must_use]
pub fn picture(pulse: Pulse, cycle: &PictureShow) -> Option<SpriteRef> {
    match pulse {
        Pulse::Unseen => None,
        Pulse::Showing(cursor) => cycle.showing(cursor).copied(),
    }
}
