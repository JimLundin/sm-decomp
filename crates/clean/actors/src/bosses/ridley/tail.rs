pub(super) mod aim;
pub mod flight;

use core::num::Wrapping;

use collision::has_radii_overlap;
use types::bounded::Bounded;
use types::bounded_quantity;
use types::{Hit, Hitbox, Pair, PushFrames, Px, Side};

use crate::bosses::ridley::phase::RidleyPhase;
use crate::population::contact::Her;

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
            self
        } else {
            u8::try_from(random % CURL_SPREAD)
                .ok()
                .and_then(|spread| Self::LEAST.get().checked_add(spread))
                .and_then(Self::new)
                .unwrap_or(self)
        }
    }
}

pub(super) fn tail_hit(
    phase: RidleyPhase,
    her: Option<&Her>,
    tip: Pair<Px>,
    reach: u8,
) -> Option<Hit> {
    let vulnerable = her.filter(|target| phase.is_tangible() && target.is_unprotected())?;
    let distance = Wrapping(u16::from(reach));
    let tip_box = Hitbox {
        centre: tip,
        radius: Pair {
            x: distance,
            y: distance,
        },
    };
    if has_radii_overlap(vulnerable.hitbox(), tip_box) {
        let Wrapping(difference) = vulnerable.position.x - tip.x;
        let gap = difference.cast_signed();
        Some(Hit {
            side: if gap >= 0 { Side::Right } else { Side::Left },
            push: PUSH,
        })
    } else {
        None
    }
}

pub(super) fn place_at_rest(ridley: Pair<Px>) -> Pair<Px> {
    Pair {
        x: ridley.x + TIP_RIGHT,
        y: ridley.y + TIP_DOWN,
    }
}
