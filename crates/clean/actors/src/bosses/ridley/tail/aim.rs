use core::num::Wrapping;

use types::bounded::{add_words, subtract_words};
use types::{Pair, Px, pixel_distance};

use crate::bosses::ridley::phase::{FlightPhase, RidleyPhase};

const TURN: u16 = 256;
const RIGHT: u16 = 64;
const UP: u16 = 128;
const OCTANT_DIVISOR: u16 = 8;
const DOWN_FROM_SAMUS: Px = core::num::Wrapping(24);
const REACH: u16 = 128;
const CHANCE_FROM: u16 = 240;
const FORWARD_ARC: u16 = 16_128;
const CHANCE_ARC: u16 = 16_384;
const FORBIDDEN_START: u16 = 24;
const FORBIDDEN_END: u16 = 232;

#[derive(Clone, Copy)]
pub(crate) struct TailAim {
    pub origin: Pair<Px>,
    pub phase: RidleyPhase,
    pub random: u16,
}

impl TailAim {
    pub(crate) fn mark(self, previous_root: Pair<Px>, samus: Pair<Px>) -> Option<u16> {
        if matches!(
            self.phase,
            RidleyPhase::InFlight(FlightPhase::Hovering) | RidleyPhase::Attacking(_)
        ) {
            self.aimed_mark(previous_root, samus)
        } else {
            None
        }
    }

    const fn arc(self, samus: Pair<Px>) -> Option<u16> {
        match self.random % TURN {
            CHANCE_FROM.. => Some(CHANCE_ARC),
            _ => self.forward_arc(samus),
        }
    }

    const fn forward_arc(self, samus: Pair<Px>) -> Option<u16> {
        if pixel_distance(samus.x, self.origin.x) < REACH {
            Some(FORWARD_ARC)
        } else {
            None
        }
    }

    fn aimed_mark(self, previous_root: Pair<Px>, samus: Pair<Px>) -> Option<u16> {
        let arc = self.arc(samus)?;
        let Pair {
            x: Wrapping(x),
            y: Wrapping(y),
        } = samus;
        let Pair {
            x: Wrapping(root_x),
            y: Wrapping(root_y),
        } = previous_root;
        let Wrapping(down_from_samus) = DOWN_FROM_SAMUS;
        let dx = subtract_words(x, root_x).cast_signed();
        let target_y = add_words(y, down_from_samus).value.get();
        let dy = subtract_words(target_y, root_y).cast_signed();
        let bearing = bearing(dx, dy);
        let offset = if is_forbidden_bearing(bearing) {
            FORBIDDEN_END
        } else {
            bearing
        };
        Some(add_words(arc, offset).value.get())
    }

    pub(crate) fn is_valid_mark(mark: u16) -> bool {
        let bearing = mark % TURN;
        let arc = subtract_words(mark, bearing);
        matches!(arc, FORWARD_ARC | CHANCE_ARC) && !is_forbidden_bearing(bearing)
    }
}

fn is_forbidden_bearing(bearing: u16) -> bool {
    (FORBIDDEN_START..FORBIDDEN_END).contains(&bearing)
}

fn bearing(dx: i16, dy: i16) -> u16 {
    let x = dx.unsigned_abs();
    let y = dy.unsigned_abs();
    let u = (x.min(y) % TURN)
        .saturating_mul(TURN)
        .checked_div(x.max(y) % TURN)
        .unwrap_or(u16::MAX)
        / OCTANT_DIVISOR;
    let first_quadrant = if y >= x { u } else { subtract_words(RIGHT, u) };
    let reflected_across = if dx < 0 {
        subtract_words(u16::MIN, first_quadrant)
    } else {
        first_quadrant
    };
    let reflected_down = if dy < 0 {
        subtract_words(UP, reflected_across)
    } else {
        reflected_across
    };
    reflected_down % TURN
}
