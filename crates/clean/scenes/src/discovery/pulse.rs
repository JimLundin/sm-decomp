use crate::discovery::state::Pulse;

use crate::discovery::scene::{Animation, SpriteRef};

#[must_use]
pub fn advanced(pulse: Pulse, cycle: &Animation) -> Pulse {
    match pulse {
        Pulse::Unseen => Pulse::Age(0),
        Pulse::Age(age) => Pulse::Age(cycle.looped_after(age)),
    }
}

#[must_use]
pub fn picture(pulse: Pulse, cycle: &Animation) -> Option<SpriteRef> {
    match pulse {
        Pulse::Unseen => None,
        Pulse::Age(age) => cycle.picture_at(age),
    }
}
