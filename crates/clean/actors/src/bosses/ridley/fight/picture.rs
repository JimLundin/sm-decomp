use crate::bosses::ridley::fight::WingBeat;
use types::bounded::{Bounded, Sum, add_words};
use types::bounded_quantity;
use types::{Pair, Px, Side};

use crate::bosses::ridley::fight::wings::FightWings;
use crate::bosses::ridley::tail::flight::{FlightTail, TAIL_SEGMENTS, TailAngle};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FightFacing {
    Left,
    Front,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlashHalf {
    First,
    Second,
}

const HURT_BASE: u16 = 13;
const EVEN_ODD_BIT: u16 = 1;
const SHOT_PARITIES: usize = 2;
const MIN_HURT_FRAMES: u16 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FightFlash {
    pub remaining: u16,
    pub accepted_shots: usize,
    pub half: FlashHalf,
}

impl FightFlash {
    pub const UNHURT: Self = Self {
        remaining: 0,
        accepted_shots: 0,
        half: FlashHalf::First,
    };

    #[must_use]
    pub const fn refresh(self) -> Option<u16> {
        if self.accepted_shots == 0 {
            None
        } else {
            Some(HURT_BASE.saturating_add(self.last_parity()))
        }
    }

    const fn last_parity(self) -> u16 {
        let parity = self.remaining & EVEN_ODD_BIT;
        if self.accepted_shots.is_multiple_of(SHOT_PARITIES) {
            parity ^ EVEN_ODD_BIT
        } else {
            parity
        }
    }

    #[must_use]
    pub fn colours(self) -> FightColours {
        let Self { remaining, .. } = self;
        if self.refresh().unwrap_or(remaining) >= MIN_HURT_FRAMES && self.half == FlashHalf::Second
        {
            FightColours::Hurt
        } else {
            FightColours::Normal
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FightColours {
    #[default]
    Normal,
    Hurt,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum TailPicture {
    Shown,
    Hidden,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FightPictureInputs {
    pub facing: FightFacing,
    pub tail: TailPicture,
    pub flash: FightFlash,
}

impl FightPictureInputs {
    pub const LEFT_UNHURT: Self = Self {
        facing: FightFacing::Left,
        tail: TailPicture::Shown,
        flash: FightFlash::UNHURT,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WingIntent {
    pub facing: Side,
    pub beat: WingBeat,
    pub anchor: Pair<Px>,
}

const ANGLES_PER_LOOK: u8 = 16;
const ROUND_TIP: TailAngle = TailAngle(8);
const RESTING_TIP: u16 = 11;
const LAST_TIP_LOOK: u16 = 15;
pub const TIP_LOOKS: usize = TailTipLook::COUNT;

bounded_quantity! {
    pub struct TailTipLook(Bounded<u8, 0, LAST_TIP_LOOK>) as u8;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TailIntent {
    pub anchors: [Pair<Px>; TAIL_SEGMENTS],
    pub tip: TailTipLook,
}

impl TailAngle {
    const fn remainder_after_adding(self, Self(other): Self) -> Self {
        let Self(left) = self;
        let Sum { value, carry: _ } = add_words(left, other);
        Self(value.get())
    }

    const fn low_byte(self) -> u8 {
        let Self(word) = self;
        let [low, _] = word.to_le_bytes();
        low
    }
}

impl TailIntent {
    #[must_use]
    pub const fn resting(place: Pair<Px>) -> Self {
        Self {
            anchors: [place; TAIL_SEGMENTS],
            tip: TailTipLook(Bounded::constant::<RESTING_TIP>()),
        }
    }

    #[must_use]
    pub fn in_flight(tail: &FlightTail) -> Self {
        let [.., penultimate, tip] = &tail.segments;
        Self::linked(tail.places(), penultimate.angle, tip.angle)
    }

    #[must_use]
    pub const fn linked(
        mut places: [Pair<Px>; TAIL_SEGMENTS],
        penultimate: TailAngle,
        last: TailAngle,
    ) -> Self {
        places.reverse();
        let linked_remainder = penultimate.remainder_after_adding(last);
        let rounded_remainder = linked_remainder.remainder_after_adding(ROUND_TIP);
        let low = rounded_remainder.low_byte();
        Self {
            anchors: places,
            tip: match TailTipLook::new(low / ANGLES_PER_LOOK) {
                Some(look) => look,
                None => TailTipLook(Bounded::HIGHEST),
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FightParts {
    pub tail: Option<TailIntent>,
    pub wing: Option<WingIntent>,
    pub colours: FightColours,
}

impl FightParts {
    #[must_use]
    pub fn at_anchor(
        wings: FightWings,
        anchor: Pair<Px>,
        tail: Option<TailIntent>,
        picture: FightPictureInputs,
    ) -> Self {
        let side = match picture.facing {
            FightFacing::Left => Some(Side::Left),
            FightFacing::Front => None,
            FightFacing::Right => Some(Side::Right),
        };
        Self {
            tail: tail.filter(|_| picture.tail == TailPicture::Shown),
            wing: side.map(|facing| WingIntent {
                facing,
                beat: wings.beat,
                anchor,
            }),
            colours: picture.flash.colours(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FightPictureStage {
    BeforeOrdinaryAnimation,
    Fighting,
    Getaway,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomLayerOrder {
    Before,
    After,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum BabyPicture {
    WithRidley,
    Separate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FightPictureOrder {
    pub opportunity: RoomLayerOrder,
    pub baby: BabyPicture,
}

impl FightPictureStage {
    #[must_use]
    pub const fn order(self) -> FightPictureOrder {
        match self {
            Self::BeforeOrdinaryAnimation => FightPictureOrder {
                opportunity: RoomLayerOrder::Before,
                baby: BabyPicture::WithRidley,
            },
            Self::Fighting => FightPictureOrder {
                opportunity: RoomLayerOrder::After,
                baby: BabyPicture::WithRidley,
            },
            Self::Getaway => FightPictureOrder {
                opportunity: RoomLayerOrder::After,
                baby: BabyPicture::Separate,
            },
        }
    }
}
