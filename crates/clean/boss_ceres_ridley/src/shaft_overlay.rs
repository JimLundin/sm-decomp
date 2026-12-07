use core::num::Wrapping;

use serde::{Deserialize, Serialize};
use types::{Pair, Px};

use crate::lights::{Lights, LightsInputs};
use crate::rules::Rules;
use crate::station::{DoorColours, DoorPalette, Stage};

const SMOKE_LIMIT: u16 = 16_384;
const EXPLOSION_QUEUE_LIMIT: u8 = 6;

macro_rules! rumble_count {
    ($name:ident, $max:ident, $doc:literal) => {
        #[doc = $doc]
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(try_from = "u8", into = "u8")]
        pub struct $name(u8);

        impl $name {
            pub const MAX: Self = Self($max);
            pub const ZERO: Self = Self(0);

            #[must_use]
            pub const fn new(value: u8) -> Option<Self> {
                if value <= Self::MAX.0 {
                    Some(Self(value))
                } else {
                    None
                }
            }

            #[must_use]
            pub const fn get(self) -> u8 {
                self.0
            }

            #[must_use]
            pub const fn count_down(self) -> Self {
                Self(self.0.saturating_sub(1))
            }
        }

        impl TryFrom<u8> for $name {
            type Error = &'static str;

            fn try_from(value: u8) -> Result<Self, Self::Error> {
                Self::new(value).ok_or(concat!(stringify!($name), " is out of range"))
            }
        }

        impl From<$name> for u8 {
            fn from(value: $name) -> Self {
                value.get()
            }
        }
    };
}

const RUMBLE_LENGTH: u8 = 48;
const TURNS_BETWEEN_BURSTS: u8 = 4;

rumble_count!(
    RumbleTurns,
    RUMBLE_LENGTH,
    "Spec: `OverlayRumbles`. Overlay turns left in the rumble, 0 through 48."
);
rumble_count!(
    BurstWait,
    TURNS_BETWEEN_BURSTS,
    "Spec: `OverlayRumbles`. Turns until the next burst, 0 through 4."
);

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
pub const fn place_shaft_overlay(stage: Stage, anchor: Pair<Px>) -> Option<OverlayPlacement> {
    if !matches!(stage, Stage::Escape) {
        return None;
    }
    Some(OverlayPlacement {
        overlay: ShaftOverlay {
            anchor,
            phase: ShaftOverlayPhase::Opening,
        },
        upload: OverlaySpriteUpload,
        door_colours: DoorColours {
            set: stage.door_colours(),
            palette: DoorPalette::Doors,
        },
    })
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

#[must_use]
pub const fn overlay_figure(overlay: &ShaftOverlay) -> Option<Pair<Px>> {
    match overlay.phase {
        ShaftOverlayPhase::Rumbling { .. } => Some(overlay.anchor),
        ShaftOverlayPhase::Opening | ShaftOverlayPhase::Hidden => None,
    }
}

pub fn turn_shaft_overlay(
    overlay: &mut ShaftOverlay,
    lights: LightsInputs,
    draw_random: impl FnOnce() -> u16,
    rules: &Rules,
) -> OverlayTurn {
    let mut out = OverlayTurn {
        figure: None,
        lights: None,
        burst: None,
        start_rotation: None,
    };
    overlay.phase = match overlay.phase {
        ShaftOverlayPhase::Opening => {
            out.lights = Some(Lights::step(lights, rules));
            ShaftOverlayPhase::Rumbling {
                remaining: RumbleTurns::MAX,
                wait: BurstWait::ZERO,
                point: BurstPoint::First,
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
    out.figure = overlay_figure(overlay);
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
