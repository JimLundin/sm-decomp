use core::num::Wrapping;

use types::bounded::Bounded;
use types::bounded_quantity;
use types::{Hit, Pair, PushFrames, Px, Side};

use crate::ceres::her::Her;
use crate::ceres::ridley_phase::RidleyPhase;

const TIP_RIGHT: Px = Wrapping(32);
const TIP_DOWN: Px = Wrapping(16);
const CURL_PLACED: u16 = 16;
const CURL_LEAST: u16 = 8;
const CURL_MOST: u16 = 23;
const CURL_CHANGES_FROM: u16 = 65_280;
const CURL_SPREAD: u16 = 16;
pub const TAIL_DAMAGE: u16 = 15;

const PUSH_FRAMES: u8 = 5;
const PUSH: PushFrames = match PushFrames::new(PUSH_FRAMES) {
    Some(push) => push,
    None => panic!("the tail's push is within the longest push"),
};

bounded_quantity! {
    pub struct TailCurl(Bounded<u8, CURL_LEAST, CURL_MOST>) as u8;
}

impl TailCurl {
    pub const PLACED: Self = Self(Bounded::constant::<CURL_PLACED>());
    const LEAST: Self = Self(Bounded::LOWEST);

    pub(crate) fn curled(self, random: u16) -> Self {
        if random < CURL_CHANGES_FROM {
            return self;
        }
        u8::try_from(random % CURL_SPREAD)
            .ok()
            .and_then(|spread| Self::LEAST.get().checked_add(spread))
            .and_then(Self::new)
            .unwrap_or(self)
    }
}

pub fn tail_hit(phase: RidleyPhase, her: Option<&Her>, tip: Pair<Px>, reach: u8) -> Option<Hit> {
    let her = her.filter(|her| phase.tangible() && her.unprotected())?;
    let gap = Pair {
        x: (her.position.x - tip.x).0.cast_signed(),
        y: (her.position.y - tip.y).0.cast_signed(),
    };
    if !within(gap.x, her.body.x, reach) || !within(gap.y, her.body.y, reach) {
        return None;
    }
    Some(Hit {
        side: if gap.x >= 0 { Side::Right } else { Side::Left },
        push: PUSH,
    })
}

fn within(gap: i16, half: Px, reach: u8) -> bool {
    u32::from(gap.unsigned_abs()) < u32::from(half.0).saturating_add(u32::from(reach))
}

pub fn place_at_rest(ridley: Pair<Px>) -> Pair<Px> {
    Pair {
        x: ridley.x + TIP_RIGHT,
        y: ridley.y + TIP_DOWN,
    }
}
