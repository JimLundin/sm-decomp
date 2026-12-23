use crate::discovery::state::{
    BabyMotion, DiscoveryOrder, DiscoveryState, Hatchling, RoomPoint, RoomPointParts, Slime, Speed,
};
use types::Pair;

use crate::discovery::rules::{ChaseStep, Rules};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BabyCall {
    Silent,
    Cries,
    Sheds(RoomPoint),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HatchRelease {
    Inside,
    Released,
}

pub(crate) fn turn(
    state: &mut DiscoveryState,
    release: HatchRelease,
    samus: Pair<i32>,
    rules: &Rules,
) -> BabyCall {
    let Some(baby) = &mut state.baby else {
        return BabyCall::Silent;
    };
    match baby.motion {
        BabyMotion::Inside if release == HatchRelease::Released => {
            baby.motion = BabyMotion::Rising {
                vertical: Speed::STILL,
                slime: Slime::Clinging,
            };
            BabyCall::Silent
        }
        BabyMotion::Inside => BabyCall::Silent,
        BabyMotion::Rising { .. } => rise(baby, samus.y, rules),
        BabyMotion::Hovering { left } => {
            baby.motion = hover(left);
            BabyCall::Silent
        }
        BabyMotion::Following { .. } => follow(baby, &mut state.order, samus, rules),
    }
}

fn rise(baby: &mut Hatchling, samus_y: i32, rules: &Rules) -> BabyCall {
    let BabyMotion::Rising { vertical, slime } = baby.motion else {
        return BabyCall::Silent;
    };
    let sheds = slime == Slime::Clinging && baby.place.y.whole() == rules.shed_y;
    let call = if sheds {
        BabyCall::Sheds(baby.place.snapped())
    } else {
        BabyCall::Silent
    };
    let target = samus_y.saturating_sub(rules.rise_height);
    let step = rules.rise.toward(target, baby.place.y, vertical);
    baby.place.y = step.place;
    baby.motion = if step.speed.negative() {
        BabyMotion::Rising {
            vertical: step.speed,
            slime: if sheds { Slime::Shed } else { slime },
        }
    } else {
        BabyMotion::Hovering {
            left: rules.hover_frames,
        }
    };
    call
}

const fn hover(left: u8) -> BabyMotion {
    let remaining = left.saturating_sub(1);
    if remaining == 0 {
        BabyMotion::Following {
            velocity: Pair {
                x: Speed::STILL,
                y: Speed::STILL,
            },
            cry: 0,
        }
    } else {
        BabyMotion::Hovering { left: remaining }
    }
}

fn follow(
    baby: &mut Hatchling,
    order: &mut DiscoveryOrder,
    samus: Pair<i32>,
    rules: &Rules,
) -> BabyCall {
    let BabyMotion::Following { velocity, cry } = baby.motion else {
        return BabyCall::Silent;
    };
    let goal_height = samus.y.saturating_sub(rules.follow_height);
    let ChaseStep {
        place: x,
        speed: vx,
    } = rules.follow.x.toward(samus.x, baby.place.x, velocity.x);
    let ChaseStep {
        place: y,
        speed: vy,
    } = rules.follow.y.toward(goal_height, baby.place.y, velocity.y);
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
