use core::num;

use crate::ceres::ceres_fight::WingBeat;
use serde::{Deserialize, Serialize};
use types::Pair;
use types::bounded::Bounded;
use types::bounded_quantity;

const FIRST_BEAT: WingBeat = WingBeat::new(0).expect("the wing cycle starts at zero");
const PLACED_BEAT_NUMBER: u8 = 5;
const PLACED_BEAT: WingBeat = WingBeat::new(PLACED_BEAT_NUMBER).expect("beat five is in the cycle");
const TAKEOFF_COUNT: u16 = 8;
const RENEWED_COUNT: u16 = 32;
const SPEED_BAND_WIDTH: u16 = 64;
const SPEED_BAND_PERIOD: u16 = 16;
const CAPPED_PACE: u8 = 48;
const PACES: [u8; 7] = [12, 14, 16, 18, 28, 32, 40];
const HALF_PACE_DIVISOR: u8 = 2;

bounded_quantity! {
    pub struct WingCount(Bounded<u8, 0, RENEWED_COUNT>) as u8;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FightWings {
    pub beat: WingBeat,
    pub remaining: WingCount,
}

impl FightWings {
    pub const PLACED: Self = Self {
        beat: PLACED_BEAT,
        remaining: WingCount(Bounded::LOWEST),
    };

    #[must_use]
    pub const fn starting_takeoff(self) -> Self {
        Self {
            remaining: WingCount(Bounded::constant::<TAKEOFF_COUNT>()),
            ..self
        }
    }

    #[must_use]
    pub fn ran(self, speed: Pair<num::Wrapping<i16>>) -> Self {
        let left = self.remaining.get().checked_sub(Self::pace(speed));
        if let Some(remaining) = left.and_then(WingCount::new) {
            return Self { remaining, ..self };
        }
        Self {
            beat: WingBeat::new(self.beat.get().saturating_add(1)).unwrap_or(FIRST_BEAT),
            remaining: WingCount(Bounded::HIGHEST),
        }
    }

    #[must_use]
    pub fn pace(speed: Pair<num::Wrapping<i16>>) -> u8 {
        let (x, y) = (speed.x.0, speed.y.0);
        if (x, y) == (0, 0) || (x, y) == (i16::MIN, i16::MIN) {
            return 0;
        }
        let magnitude = x.unsigned_abs().max(y.unsigned_abs());
        let band = usize::from(magnitude / SPEED_BAND_WIDTH % SPEED_BAND_PERIOD);
        let pace = PACES.get(band).copied().unwrap_or(CAPPED_PACE);
        if y < 0 {
            pace
        } else {
            pace / HALF_PACE_DIVISOR
        }
    }
}
