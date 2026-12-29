use crate::discovery::state::{
    BabyMotion, DiscoveryOrder, DiscoveryState, Hatchling, RoomPoint, Slime, Speed, snapped_point,
};
use types::Pair;

use crate::discovery::rules::Rules;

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

struct BabyTurn {
    baby: Hatchling,
    call: BabyCall,
    new_order: Option<DiscoveryOrder>,
}

impl BabyTurn {
    const fn quiet(baby: Hatchling) -> Self {
        Self {
            baby,
            call: BabyCall::Silent,
            new_order: None,
        }
    }
}

fn turn(baby: Hatchling, release: HatchRelease, samus: Pair<i32>, rules: &Rules) -> BabyTurn {
    match baby.motion {
        BabyMotion::Inside => {
            let after_release = match release {
                HatchRelease::Inside => baby,
                HatchRelease::Released => Hatchling {
                    motion: BabyMotion::Rising {
                        vertical: Speed::STILL,
                        slime: Slime::Clinging,
                    },
                    ..baby
                },
            };
            BabyTurn::quiet(after_release)
        }
        BabyMotion::Rising { .. } => rise(baby, samus.y, rules),
        BabyMotion::Hovering { left } => BabyTurn::quiet(Hatchling {
            motion: hover(left),
            ..baby
        }),
        BabyMotion::Following { .. } => follow(baby, samus, rules),
    }
}

fn rise(baby: Hatchling, samus_y: i32, rules: &Rules) -> BabyTurn {
    let BabyMotion::Rising { vertical, slime } = baby.motion else {
        return BabyTurn::quiet(baby);
    };
    let call = if slime == Slime::Clinging && baby.place.y.whole() == rules.shed_y {
        BabyCall::Sheds(snapped_point(baby.place))
    } else {
        BabyCall::Silent
    };
    let target = samus_y.saturating_sub(rules.rise_height);
    let step = rules.rise.toward(target, baby.place.y, vertical);
    let motion = if step.speed.is_negative() {
        BabyMotion::Rising {
            vertical: step.speed,
            slime: match call {
                BabyCall::Sheds(_) => Slime::Shed,
                BabyCall::Silent | BabyCall::Cries => slime,
            },
        }
    } else {
        BabyMotion::Hovering {
            left: rules.hover_frames,
        }
    };
    BabyTurn {
        baby: Hatchling {
            place: Pair {
                x: baby.place.x,
                y: step.place,
            },
            motion,
            ..baby
        },
        call,
        new_order: None,
    }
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

fn follow(baby: Hatchling, samus: Pair<i32>, rules: &Rules) -> BabyTurn {
    let BabyMotion::Following { velocity, cry } = baby.motion else {
        return BabyTurn::quiet(baby);
    };
    let goal_height = samus.y.saturating_sub(rules.follow_height);
    let x = rules.follow.x.toward(samus.x, baby.place.x, velocity.x);
    let y = rules.follow.y.toward(goal_height, baby.place.y, velocity.y);
    let order = if x.speed.is_negative() {
        DiscoveryOrder::SceneFirst
    } else {
        DiscoveryOrder::SamusFirst
    };
    let cry_age = if cry < rules.last_cry {
        cry.saturating_add(1)
    } else {
        cry
    };
    BabyTurn {
        baby: Hatchling {
            place: Pair {
                x: x.place,
                y: y.place,
            },
            motion: BabyMotion::Following {
                velocity: Pair {
                    x: x.speed,
                    y: y.speed,
                },
                cry: cry_age,
            },
            ..baby
        },
        call: cry_between(cry, cry_age, rules),
        new_order: Some(order),
    }
}

const fn cry_between(before: u8, after: u8, rules: &Rules) -> BabyCall {
    if before != after && (after == rules.first_cry || after == rules.last_cry) {
        BabyCall::Cries
    } else {
        BabyCall::Silent
    }
}

impl DiscoveryState {
    pub(crate) fn advance_hatchling(
        &mut self,
        release: HatchRelease,
        samus: Pair<i32>,
        rules: &Rules,
    ) -> BabyCall {
        let Some(hatchling) = self.baby else {
            return BabyCall::Silent;
        };
        let turn = turn(hatchling, release, samus, rules);
        self.baby = Some(turn.baby);
        if let Some(order) = turn.new_order {
            self.order = order;
        }
        turn.call
    }
}
