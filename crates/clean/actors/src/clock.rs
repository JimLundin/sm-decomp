use serde::{Deserialize, Serialize};
use types::bounded::add_words;
use types::{Pair, Px, is_pixel_below, shifted_pixel};

const SHAKE_REFRESH: u16 = 2;
const SHAKE_PERIOD: u16 = 4;
const SHAKE_LEFT_PHASE: u16 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Participation {
    Ran,
    Skipped,
}

impl Participation {
    pub fn run<T, E>(&mut self, turn: impl FnOnce() -> Result<T, E>) -> Result<T, E> {
        *self = Self::Ran;
        turn()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActorClock {
    pub count: u16,
    pub shake: u16,
}

impl ActorClock {
    pub const PLACED: Self = Self { count: 0, shake: 0 };

    pub fn advance(&mut self, participation: Participation) {
        if participation == Participation::Ran {
            self.count = add_words(self.count, 1).value.get();
        }
    }

    pub fn refresh(&mut self, participation: Participation) {
        if participation == Participation::Ran {
            self.shake = SHAKE_REFRESH;
        }
    }

    pub(crate) const fn hold_shake(&mut self, frames_left: u16) {
        self.shake = frames_left;
    }

    pub(crate) const fn spend_shake(&mut self) -> i16 {
        if self.shake == 0 {
            0
        } else {
            self.shake = self.shake.saturating_sub(1);
            shake_offset(self.count)
        }
    }
}

pub(crate) const fn shake_offset(count: u16) -> i16 {
    if count % SHAKE_PERIOD < SHAKE_LEFT_PHASE {
        1
    } else {
        -1
    }
}

const SPAN: i16 = 256;
const ABOVE: i16 = 8;
const BELOW: i16 = 248;

/// Each edge compares the signed difference after the entire sum wraps.
pub(crate) const fn in_window(actor: Pair<Px>, camera: Pair<Px>, width: u16) -> bool {
    let w = width.cast_signed();
    !is_pixel_below(shifted_pixel(actor.x, w), camera.x)
        && !is_pixel_below(shifted_pixel(shifted_pixel(camera.x, SPAN), w), actor.x)
        && !is_pixel_below(shifted_pixel(actor.y, ABOVE), camera.y)
        && !is_pixel_below(shifted_pixel(camera.y, BELOW), actor.y)
}
