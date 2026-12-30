use core::num::Wrapping;

use types::{Fixed, Pair, Parts, Px, is_pixel_below, px};

use crate::input::{Ascent, Frame, LeadSetting, Reading, Travel};
use crate::rules::Rules;

pub(crate) const fn is_before(a: Px, b: Px) -> bool {
    is_pixel_below(a, b)
}

pub(crate) const fn is_exceeding(Wrapping(a): Px, Wrapping(b): Px) -> bool {
    a > b
}

pub(crate) const fn max_by_before(a: Px, b: Px) -> Px {
    if is_before(a, b) { b } else { a }
}

pub(crate) const fn min_by_exceeds(a: Px, b: Px) -> Px {
    if is_exceeding(a, b) { b } else { a }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Going {
    Back,
    Forward,
}

impl Going {
    fn towards(camera: Px, aim: Px) -> Option<Self> {
        if aim == camera {
            None
        } else {
            Some(Self::side(camera, aim))
        }
    }

    const fn side(camera: Px, aim: Px) -> Self {
        if is_before(aim, camera) {
            Self::Back
        } else {
            Self::Forward
        }
    }

    fn by(self, camera: Fixed, speed: Fixed) -> Fixed {
        match self {
            Self::Back => camera - speed,
            Self::Forward => camera + speed,
        }
    }

    const fn is_past_aim(self, reached: Px, aim: Px) -> bool {
        let [first, second] = match self {
            Self::Back => [reached, aim],
            Self::Forward => [aim, reached],
        };
        is_before(first, second)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Move {
    pub(crate) going: Going,
    pub(crate) reached: Px,
    pub(crate) stopped: Fixed,
}

pub(crate) fn aim(rules: &Rules, frame: &Frame, lead: LeadSetting, reading: Reading) -> Pair<Px> {
    let samus = &frame.samus;
    let travel = match reading.travel {
        Travel::WithFacing => samus.facing,
        Travel::Backwards => samus.facing.back(),
    };
    let heights = frame.room.heights;
    let height = match reading.ascent {
        Ascent::NotRising => heights.while_not_rising,
        Ascent::Rising => heights.while_rising,
    };
    Pair {
        x: samus.position.x.pixel() - rules.lead(lead, travel),
        y: samus.position.y.pixel() - height,
    }
}

pub(crate) fn speed(rules: &Rules, samus: Fixed, seen: Fixed) -> Fixed {
    distance(samus, seen) + rules.extra
}

pub(crate) fn distance(samus: Fixed, seen: Fixed) -> Fixed {
    if is_before(samus.pixel(), seen.pixel()) {
        seen - samus
    } else {
        samus - seen
    }
}

pub(crate) fn chase(camera: Fixed, aim: Px, speed: Fixed) -> Option<Move> {
    let going = Going::towards(camera.pixel(), aim)?;
    let moved = going.by(camera, speed);
    let reached = moved.pixel();
    let stopped = if going.is_past_aim(reached, aim) {
        px(aim)
    } else {
        moved
    };
    Some(Move {
        going,
        reached,
        stopped,
    })
}
