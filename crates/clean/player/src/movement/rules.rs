use core::num::Wrapping;
use core::ops::{Range, RangeInclusive};
use types::{Fixed, Item, Parts, Px, Set, ZERO, fixed, is_part_below};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SpeedCap {
    Wordwise,
    Exact,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gait {
    Running,
    Rolling,
    Moonwalking,
    StraightJump,
    SpinJump,
    Falling,
    Turning,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Limits {
    pub step: Fixed,
    pub top: Fixed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Speeds {
    pub running: Limits,
    pub rolling: Limits,
    pub moonwalking: Limits,
    pub straight_jump: Limits,
    pub spin_jump: Limits,
    pub falling: Limits,
    pub turning: Limits,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Lowers {
    Crouch,
    Morph,
    Nothing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct WithItem {
    pub item: Item,
    pub without: Fixed,
    pub with: Fixed,
}

impl WithItem {
    #[must_use]
    pub fn of(self, items: &Set<Item>) -> Fixed {
        if items.contains(self.item) {
            self.with
        } else {
            self.without
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Bounces {
    None,
    Once,
    Twice,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounce {
    pub slower: Fixed,
    pub then: Bounces,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "[BounceRow; 2]", into = "[BounceRow; 2]")]
pub struct BounceRules {
    pub first: Bounce,
    pub second: Bounce,
}

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
struct BounceRow {
    at: Bounces,
    slower: Fixed,
    then: Bounces,
}

impl BounceRow {
    const fn bounce(self) -> Bounce {
        Bounce {
            slower: self.slower,
            then: self.then,
        }
    }
}

impl TryFrom<[BounceRow; 2]> for BounceRules {
    type Error = &'static str;

    fn try_from([a, b]: [BounceRow; 2]) -> Result<Self, Self::Error> {
        match (a.at, b.at) {
            (Bounces::None, Bounces::Once) => Ok(Self {
                first: a.bounce(),
                second: b.bounce(),
            }),
            (Bounces::Once, Bounces::None) => Ok(Self {
                first: b.bounce(),
                second: a.bounce(),
            }),
            _ => Err("bounce rules require one row each for None and Once"),
        }
    }
}

impl From<BounceRules> for [BounceRow; 2] {
    fn from(rules: BounceRules) -> Self {
        [
            BounceRow {
                at: Bounces::None,
                slower: rules.first.slower,
                then: rules.first.then,
            },
            BounceRow {
                at: Bounces::Once,
                slower: rules.second.slower,
                then: rules.second.then,
            },
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BoosterJumpLift {
    Unchanged,
    Lifts,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MovementRules {
    pub speed_cap: SpeedCap,
    pub speeds: Speeds,
    pub brake: Fixed,
    pub dash_gain: Fixed,
    pub dash_cap: WithItem,
    pub jump: WithItem,
    pub wall_jump: WithItem,
    pub booster_lifts_jumps: BoosterJumpLift,
    pub bounce: Fixed,
    pub bounce_threshold: Px,
    pub bounces: BounceRules,
    pub crouch_lift: Fixed,
    pub space_jump: Range<u16>,
    pub held_through: RangeInclusive<u16>,
    pub held_long: RangeInclusive<u16>,
    pub gravity: Fixed,
    pub fall_settle_px: Px,
    pub ground_pull: Fixed,
    pub wall_reach: Fixed,
    pub move_limit: Px,
    pub aim_step: Fixed,
    pub elevator_descent: Fixed,
    pub long_look: Fixed,
    pub small_body: Px,
    pub crouch_lowers: Fixed,
    pub morph_lowers: Fixed,
    pub push_rise: Fixed,
    pub push: Limits,
    pub push_brake: Fixed,
    pub leap: Limits,
}

const VANILLA: MovementRules = MovementRules {
    speed_cap: SpeedCap::Wordwise,
    speeds: Speeds {
        running: Limits {
            step: Wrapping(0x3000),
            top: Wrapping(0x2_C000),
        },
        rolling: Limits {
            step: Wrapping(0xC000),
            top: Wrapping(0x3_4000),
        },
        moonwalking: Limits {
            step: Wrapping(0xC000),
            top: Wrapping(0x8000),
        },
        straight_jump: Limits {
            step: Wrapping(0xC000),
            top: Wrapping(0x1_4000),
        },
        spin_jump: Limits {
            step: Wrapping(0xC000),
            top: Wrapping(0x1_6000),
        },
        falling: Limits {
            step: Wrapping(0xC000),
            top: Wrapping(0x1_0000),
        },
        turning: Limits {
            step: Wrapping(0xC000),
            top: Wrapping(0),
        },
    },
    brake: Wrapping(0x8000),
    dash_gain: Wrapping(0x1000),
    dash_cap: WithItem {
        item: Item::SpeedBooster,
        without: Wrapping(0x2_0000),
        with: Wrapping(0x7_0000),
    },
    jump: WithItem {
        item: Item::HiJumpBoots,
        without: Wrapping(0x4_E000),
        with: Wrapping(0x6_0000),
    },
    wall_jump: WithItem {
        item: Item::HiJumpBoots,
        without: Wrapping(0x4_A000),
        with: Wrapping(0x5_8000),
    },
    booster_lifts_jumps: BoosterJumpLift::Lifts,
    bounce: Wrapping(0x1_0000),
    bounce_threshold: Wrapping(3),
    bounces: BounceRules {
        first: Bounce {
            slower: Wrapping(0),
            then: Bounces::Once,
        },
        second: Bounce {
            slower: Wrapping(0x1_0000),
            then: Bounces::Twice,
        },
    },
    crouch_lift: Wrapping(0xA_0000),
    space_jump: 0x280..0x500,
    held_through: 1..=8,
    held_long: 32_777..=65_535,
    gravity: Wrapping(0x1C00),
    fall_settle_px: Wrapping(5),
    ground_pull: Wrapping(0x1_0000),
    wall_reach: Wrapping(0x8_0000),
    move_limit: Wrapping(15),
    aim_step: Wrapping(0x1_0000),
    elevator_descent: Wrapping(0x1_0000),
    long_look: Wrapping(0x8_0000),
    small_body: Wrapping(8),
    crouch_lowers: Wrapping(0x5_0000),
    morph_lowers: Wrapping(0x9_0000),
    push_rise: Wrapping(0x5_0000),
    push: Limits {
        step: Wrapping(0x1_8000),
        top: Wrapping(0x5_0000),
    },
    push_brake: Wrapping(0x8000),
    leap: Limits {
        step: Wrapping(0xC000),
        top: Wrapping(0x5_0000),
    },
};

impl Default for MovementRules {
    fn default() -> Self {
        VANILLA
    }
}

impl MovementRules {
    #[must_use]
    pub const fn limits(&self, gait: Gait) -> Limits {
        let s = &self.speeds;
        match gait {
            Gait::Running => s.running,
            Gait::Rolling => s.rolling,
            Gait::Moonwalking => s.moonwalking,
            Gait::StraightJump => s.straight_jump,
            Gait::SpinJump => s.spin_jump,
            Gait::Falling => s.falling,
            Gait::Turning => s.turning,
        }
    }

    #[must_use]
    pub const fn lowers(&self, by: Lowers) -> Fixed {
        match by {
            Lowers::Crouch => self.crouch_lowers,
            Lowers::Morph => self.morph_lowers,
            Lowers::Nothing => ZERO,
        }
    }

    #[must_use]
    pub fn cap(&self, speed: Fixed, top: Fixed) -> Fixed {
        match self.speed_cap {
            SpeedCap::Wordwise => wordwise_cap(speed, top),
            SpeedCap::Exact => speed.min(top),
        }
    }

    #[must_use]
    pub fn rise_speed(&self, base: WithItem, items: &Set<Item>, dash: Fixed) -> Fixed {
        let speed = base.of(items);
        if self.booster_lifts_jumps == BoosterJumpLift::Lifts && items.contains(Item::SpeedBooster)
        {
            let types::FixedWords {
                pixel,
                sub: fraction,
            } = speed.words();
            let types::FixedWords {
                pixel: dash_pixel,
                sub: dash_fraction,
            } = dash.words();
            fixed(
                Wrapping(pixel) + Wrapping(dash_pixel >> 1),
                fraction.wrapping_add(dash_fraction),
            )
        } else {
            speed
        }
    }
}

fn wordwise_cap(speed: Fixed, top: Fixed) -> Fixed {
    let types::FixedWords {
        pixel,
        sub: fraction,
    } = speed.words();
    let types::FixedWords {
        pixel: top_pixel,
        sub: top_fraction,
    } = top.words();
    if is_part_below(pixel, top_pixel)
        || pixel == top_pixel && (fraction == top_fraction || is_part_below(fraction, top_fraction))
    {
        speed
    } else {
        top
    }
}

#[cfg(test)]
mod tests;
