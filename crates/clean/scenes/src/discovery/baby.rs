use crate::discovery::state::{
    BabyMotion, DiscoveryOrder, Hatchling, RoomPoint, RoomPointParts, Slime, Speed,
};
use types::Pair;

use crate::discovery::rules::Rules;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BabyCall {
    Silent,
    Cries,
    Sheds(RoomPoint),
}

pub fn turn(
    baby: &mut Hatchling,
    order: &mut DiscoveryOrder,
    released: bool,
    samus: Pair<i32>,
    rules: &Rules,
) -> BabyCall {
    match baby.motion {
        BabyMotion::Inside => {
            emerge(baby, released);
            BabyCall::Silent
        }
        BabyMotion::Rising { vertical, slime } => rise(baby, vertical, slime, samus.y, rules),
        BabyMotion::Hovering { left } => {
            hover(baby, left);
            BabyCall::Silent
        }
        BabyMotion::Following { velocity, cry } => follow(baby, order, velocity, cry, samus, rules),
    }
}

const fn emerge(baby: &mut Hatchling, released: bool) {
    if released {
        baby.motion = BabyMotion::Rising {
            vertical: Speed::STILL,
            slime: Slime::Clinging,
        };
    }
}

fn rise(
    baby: &mut Hatchling,
    vertical: Speed,
    slime: Slime,
    samus_y: i32,
    rules: &Rules,
) -> BabyCall {
    let sheds = slime == Slime::Clinging && baby.place.y.whole() == rules.shed_y;
    let call = if sheds {
        BabyCall::Sheds(baby.place.snapped())
    } else {
        BabyCall::Silent
    };
    let target = samus_y.saturating_sub(rules.rise_height);
    let (y, vertical) = rules.rise.toward(target, baby.place.y, vertical);
    baby.place.y = y;
    baby.motion = if vertical.negative() {
        BabyMotion::Rising {
            vertical,
            slime: if sheds { Slime::Shed } else { slime },
        }
    } else {
        BabyMotion::Hovering {
            left: rules.hover_frames,
        }
    };
    call
}

const fn hover(baby: &mut Hatchling, left: u8) {
    let left = left.saturating_sub(1);
    baby.motion = if left == 0 {
        BabyMotion::Following {
            velocity: Pair {
                x: Speed::STILL,
                y: Speed::STILL,
            },
            cry: 0,
        }
    } else {
        BabyMotion::Hovering { left }
    };
}

fn follow(
    baby: &mut Hatchling,
    order: &mut DiscoveryOrder,
    velocity: Pair<Speed>,
    cry: u8,
    samus: Pair<i32>,
    rules: &Rules,
) -> BabyCall {
    let goal_height = samus.y.saturating_sub(rules.follow_height);
    let (x, vx) = rules.follow.x.toward(samus.x, baby.place.x, velocity.x);
    let (y, vy) = rules.follow.y.toward(goal_height, baby.place.y, velocity.y);
    baby.place = Pair { x, y };
    *order = if vx.negative() {
        DiscoveryOrder::SceneFirst
    } else {
        DiscoveryOrder::SamusFirst
    };
    let cry_age = if cry < rules.last_cry {
        cry.saturating_add(1)
    } else {
        cry
    };
    baby.motion = BabyMotion::Following {
        velocity: Pair { x: vx, y: vy },
        cry: cry_age,
    };
    if cry_age != cry && (cry_age == rules.first_cry || cry_age == rules.last_cry) {
        BabyCall::Cries
    } else {
        BabyCall::Silent
    }
}
