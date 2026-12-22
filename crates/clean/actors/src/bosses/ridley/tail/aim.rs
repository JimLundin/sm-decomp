use types::{Pair, Px};

use crate::bosses::ridley::phase::{FlightPhase, RidleyPhase};

const TURN: u16 = 256;
const RIGHT: u16 = 64;
const UP: u16 = 128;
const LEFT: u16 = 192;
const OCTANT_DIVISOR: u16 = 8;
const DOWN_FROM_HER: u16 = 24;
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
    pub(crate) fn mark(self, previous_root: Pair<Px>, her: Pair<Px>) -> Option<u16> {
        if !matches!(
            self.phase,
            RidleyPhase::InFlight(FlightPhase::Hovering) | RidleyPhase::Attacking(_)
        ) {
            return None;
        }
        let arc = if self.random % TURN >= CHANCE_FROM {
            CHANCE_ARC
        } else if (her.x - self.origin.x).0.cast_signed().unsigned_abs() < REACH {
            FORWARD_ARC
        } else {
            return None;
        };
        let dx = (her.x - previous_root.x).0.cast_signed();
        let dy = her
            .y
            .0
            .wrapping_add(DOWN_FROM_HER)
            .wrapping_sub(previous_root.y.0)
            .cast_signed();
        let bearing = bearing(dx, dy);
        let offset = if (FORBIDDEN_START..FORBIDDEN_END).contains(&bearing) {
            FORBIDDEN_END
        } else {
            bearing
        };
        Some(arc.wrapping_add(offset))
    }

    pub(crate) fn valid_mark(mark: u16) -> bool {
        let bearing = mark % TURN;
        let arc = mark.wrapping_sub(bearing);
        matches!(arc, FORWARD_ARC | CHANCE_ARC)
            && !(FORBIDDEN_START..FORBIDDEN_END).contains(&bearing)
    }
}

fn bearing(dx: i16, dy: i16) -> u16 {
    let x = dx.unsigned_abs();
    let y = dy.unsigned_abs();
    let u = (x.min(y) % TURN)
        .saturating_mul(TURN)
        .checked_div(x.max(y) % TURN)
        .unwrap_or(u16::MAX)
        / OCTANT_DIVISOR;
    let raw = match (y >= x, dx >= 0, dy >= 0) {
        (true, true, true) => u,
        (true, true, false) => UP.wrapping_sub(u),
        (true, false, true) => 0_u16.wrapping_sub(u),
        (true, false, false) => UP.wrapping_add(u),
        (false, true, true) => RIGHT.wrapping_sub(u),
        (false, true, false) => RIGHT.wrapping_add(u),
        (false, false, true) => LEFT.wrapping_add(u),
        (false, false, false) => LEFT.wrapping_sub(u),
    };
    raw % TURN
}
