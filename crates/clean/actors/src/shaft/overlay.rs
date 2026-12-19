use core::num::Wrapping;

use serde::{Deserialize, Serialize};
use types::{Pair, Px, bounded_end_steps, bounded_quantity};

use crate::clock::{ActorClock, Participation};
use crate::population::rules::Rules;
use crate::population::stage::{DoorColours, DoorOwner, Stage};
use crate::shaft::lights::{Lights, LightsInputs};

const SMOKE_LIMIT: u16 = 16_384;
const EXPLOSION_QUEUE_LIMIT: u8 = 6;

const RUMBLE_LENGTH: u16 = 48;
const TURNS_BETWEEN_BURSTS: u16 = 4;

bounded_quantity! {
    pub struct RumbleTurns(Bounded<u8, 0, RUMBLE_LENGTH>) as u8;
}

bounded_end_steps! {
    impl RumbleTurns {
        pub const ZERO = LOWEST;
        pub const MAX = HIGHEST;
        pub fn count_up = ONE_ABOVE;
        pub fn count_down = ONE_BELOW;
    }
}

bounded_quantity! {
    pub struct BurstWait(Bounded<u8, 0, TURNS_BETWEEN_BURSTS>) as u8;
}

bounded_end_steps! {
    impl BurstWait {
        pub const ZERO = LOWEST;
        pub const MAX = HIGHEST;
        pub fn count_up = ONE_ABOVE;
        pub fn count_down = ONE_BELOW;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BurstPoint {
    First,
    Second,
    Third,
    Fourth,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShaftOverlayPhase {
    Opening,
    Rumbling {
        remaining: RumbleTurns,
        wait: BurstWait,
        point: BurstPoint,
    },
    Hidden,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShaftOverlay {
    pub clock: ActorClock,
    pub anchor: Pair<Px>,
    pub phase: ShaftOverlayPhase,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OverlaySpriteUpload;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OverlayPlacement {
    pub overlay: ShaftOverlay,
    pub upload: OverlaySpriteUpload,
    pub door_colours: DoorColours,
}

#[must_use]
pub const fn place_shaft_overlay(stage: Stage, anchor: Pair<Px>) -> OverlayPlacement {
    OverlayPlacement {
        overlay: ShaftOverlay {
            clock: ActorClock::PLACED,
            anchor,
            phase: ShaftOverlayPhase::Opening,
        },
        upload: OverlaySpriteUpload,
        door_colours: DoorColours {
            colours: stage.door_colours(),
            over: DoorOwner::Doors,
        },
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum RumbleParticle {
    Smoke,
    SmallExplosion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RumbleBurst {
    pub particle: RumbleParticle,
    pub centre: Pair<Px>,
    pub sound_limit: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StartShaftRotation;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OverlayTurn {
    pub figure: Option<Pair<Px>>,
    pub lights: Option<Lights>,
    pub burst: Option<RumbleBurst>,
    pub start_rotation: Option<StartShaftRotation>,
}

const fn figure_after_turn(overlay: ShaftOverlay) -> Option<Pair<Px>> {
    match overlay.phase {
        ShaftOverlayPhase::Opening | ShaftOverlayPhase::Rumbling { .. } => Some(overlay.anchor),
        ShaftOverlayPhase::Hidden => None,
    }
}

const fn rumble_starts() -> ShaftOverlayPhase {
    ShaftOverlayPhase::Rumbling {
        remaining: RumbleTurns::MAX,
        wait: BurstWait::ZERO,
        point: BurstPoint::First,
    }
}

pub fn turn_shaft_overlay(
    overlay: &mut ShaftOverlay,
    lights: LightsInputs,
    draw_random: impl FnOnce() -> u16,
    rules: &Rules,
) -> OverlayTurn {
    overlay.clock.advance(Participation::Ran);
    let mut out = OverlayTurn {
        figure: None,
        lights: None,
        burst: None,
        start_rotation: None,
    };
    overlay.phase = match overlay.phase {
        ShaftOverlayPhase::Opening => {
            out.lights = Some(Lights::step(lights, rules));
            match lights.stage {
                Stage::Escape => rumble_starts(),
                Stage::Calm | Stage::Getaway => ShaftOverlayPhase::Opening,
            }
        }
        ShaftOverlayPhase::Rumbling {
            remaining: RumbleTurns::ZERO,
            ..
        } => {
            out.start_rotation = Some(StartShaftRotation);
            ShaftOverlayPhase::Hidden
        }
        ShaftOverlayPhase::Rumbling {
            remaining,
            wait: BurstWait::ZERO,
            point,
        } => {
            out.burst = Some(burst(overlay.anchor, point, draw_random()));
            ShaftOverlayPhase::Rumbling {
                remaining: remaining.count_down(),
                wait: BurstWait::MAX,
                point: next_point(point),
            }
        }
        ShaftOverlayPhase::Rumbling {
            remaining,
            wait,
            point,
        } => ShaftOverlayPhase::Rumbling {
            remaining: remaining.count_down(),
            wait: wait.count_down(),
            point,
        },
        ShaftOverlayPhase::Hidden => {
            out.lights = Some(Lights::step(lights, rules));
            ShaftOverlayPhase::Hidden
        }
    };
    out.figure = figure_after_turn(*overlay);
    out
}

fn burst(anchor: Pair<Px>, point: BurstPoint, random: u16) -> RumbleBurst {
    let (x, y) = burst_offset(point);
    RumbleBurst {
        particle: if random < SMOKE_LIMIT {
            RumbleParticle::Smoke
        } else {
            RumbleParticle::SmallExplosion
        },
        centre: Pair {
            x: anchor.x + Wrapping(x.cast_unsigned()),
            y: anchor.y + Wrapping(y.cast_unsigned()),
        },
        sound_limit: EXPLOSION_QUEUE_LIMIT,
    }
}

const fn burst_offset(point: BurstPoint) -> (i16, i16) {
    match point {
        BurstPoint::First => (2, 12),
        BurstPoint::Second => (-2, 22),
        BurstPoint::Third => (0, 4),
        BurstPoint::Fourth => (-4, -8),
    }
}

const fn next_point(point: BurstPoint) -> BurstPoint {
    match point {
        BurstPoint::First => BurstPoint::Second,
        BurstPoint::Second => BurstPoint::Third,
        BurstPoint::Third => BurstPoint::Fourth,
        BurstPoint::Fourth => BurstPoint::First,
    }
}
