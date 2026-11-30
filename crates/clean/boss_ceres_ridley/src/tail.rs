use core::num::Wrapping;

use types::{Hit, Pair, PushFrames, Px, Side};

use crate::her::Her;

const TIP_RIGHT: Px = Wrapping(32);
const TIP_DOWN: Px = Wrapping(16);
const CURL_PLACED: u8 = 16;
const CURL_LEAST: u8 = 8;
const CURL_MOST: u8 = 23;
const CURL_CHANGES_FROM: u16 = 65_280;
const CURL_SPREAD: u16 = 16;
pub const TAIL_DAMAGE: u16 = 15;

const PUSH_FRAMES: u8 = 5;
const PUSH: PushFrames = match PushFrames::new(PUSH_FRAMES) {
    Some(push) => push,
    None => panic!("the tail's push is within the longest push"),
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TailCurl(u8);

impl TailCurl {
    pub const PLACED: Self = Self(CURL_PLACED);

    #[must_use]
    pub const fn new(curl: u8) -> Option<Self> {
        if curl >= CURL_LEAST && curl <= CURL_MOST {
            Some(Self(curl))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }

    pub(crate) fn curled(self, random: u16) -> Self {
        if random < CURL_CHANGES_FROM {
            return self;
        }
        u8::try_from(random % CURL_SPREAD)
            .ok()
            .and_then(|spread| CURL_LEAST.checked_add(spread))
            .map_or(self, Self)
    }
}

pub fn tail_hit(tangible: bool, her: Option<&Her>, tip: Pair<Px>, reach: u8) -> Option<Hit> {
    let her = her.filter(|her| tangible && her.unprotected())?;
    let gap = Pair {
        x: (her.position.x - tip.x).0.cast_signed(),
        y: (her.position.y - tip.y).0.cast_signed(),
    };
    let in_reach = within(gap.x, her.body.x, reach) && within(gap.y, her.body.y, reach);
    in_reach.then_some(Hit {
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
