use serde::{Deserialize, Serialize};

use crate::{Pair, Px};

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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShaftView {
    pub pivot: Pair<Px>,
    pub matrix: [i16; 4],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TiltDirection {
    Forward,
    Backward,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShaftRotation {
    pub active: bool,
    pub next: usize,
    pub direction: TiltDirection,
    pub hold: u16,
    pub view: ShaftView,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VentDrawOffset(pub Pair<i32>);

impl VentDrawOffset {
    pub const ZERO: Self = Self(Pair { x: 0, y: 0 });
}
