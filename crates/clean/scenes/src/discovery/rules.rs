use crate::discovery::state::{Coord, Speed};
use types::Pair;

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Chase {
    pub rate: Speed,
    pub limit: Speed,
}

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Rules {
    pub approach_x: i32,
    pub floor_y: i32,
    pub rise_height: i32,
    pub rise: Chase,
    pub hover_frames: u8,
    pub shed_y: i32,
    pub follow_height: i32,
    pub follow: Pair<Chase>,
    pub first_cry: u8,
    pub last_cry: u8,
}

impl Rules {
    pub(crate) const REFERENCE: Self = Self {
        approach_x: 169,
        floor_y: 168,
        rise_height: 32,
        rise: Chase {
            rate: Speed(1),
            limit: Speed(17),
        },
        hover_frames: 128,
        shed_y: 145,
        follow_height: 8,
        follow: Pair {
            x: Chase {
                rate: Speed(1),
                limit: Speed(20),
            },
            y: Chase {
                rate: Speed(1),
                limit: Speed(17),
            },
        },
        first_cry: 64,
        last_cry: 128,
    };
}

pub(super) struct ChaseStep {
    pub place: Coord,
    pub speed: Speed,
}

impl Chase {
    #[must_use]
    pub(super) fn toward(self, target: i32, place: Coord, speed: Speed) -> ChaseStep {
        let directed_speed = if target >= place.whole() {
            speed.increase_to(self.rate, self.limit)
        } else {
            speed.decrease_to(self.rate, self.limit)
        };
        ChaseStep {
            place: place.moved(directed_speed.per_frame()),
            speed: directed_speed,
        }
    }
}

impl Speed {
    fn increase_to(self, rate: Self, limit: Self) -> Self {
        let Self(current) = self;
        let Self(rate_word) = rate;
        let Self(limit_word) = limit;
        Self(current.saturating_add(rate_word).min(limit_word))
    }

    fn decrease_to(self, rate: Self, limit: Self) -> Self {
        let Self(current) = self;
        let Self(rate_word) = rate;
        let Self(limit_word) = limit;
        Self(
            current
                .saturating_sub(rate_word)
                .max(limit_word.saturating_neg()),
        )
    }
}
