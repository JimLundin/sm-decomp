use crate::bosses::ridley::fight::WingBeat;
use types::bounded::Bounded;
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
            return None;
        }
        let parity = self.remaining & EVEN_ODD_BIT;
        let last_parity = if self.accepted_shots.is_multiple_of(SHOT_PARITIES) {
            parity ^ EVEN_ODD_BIT
        } else {
            parity
        };
        Some(HURT_BASE.saturating_add(last_parity))
    }

    #[must_use]
    pub fn colours(self) -> FightColours {
        if self.refresh().unwrap_or(self.remaining) >= MIN_HURT_FRAMES
            && self.half == FlashHalf::Second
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TailPicture {
    Shown,
    Hidden,
}

impl From<bool> for TailPicture {
    fn from(shown: bool) -> Self {
        if shown { Self::Shown } else { Self::Hidden }
    }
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
const ROUND_TIP: u16 = 8;
const RESTING_TIP: u16 = 11;
const LAST_TIP_LOOK: u16 = 15;
pub const TIP_LOOKS: usize = {
    let mut bytes = 0_usize.to_le_bytes();
    let [low, high, ..] = &mut bytes;
    [*low, *high] = LAST_TIP_LOOK.to_le_bytes();
    usize::from_le_bytes(bytes).strict_add(1)
};

bounded_quantity! {
    pub struct TailTipLook(Bounded<u8, 0, LAST_TIP_LOOK>) as u8;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TailIntent {
    pub anchors: [Pair<Px>; TAIL_SEGMENTS],
    pub tip: TailTipLook,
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
        let sum = penultimate.0.wrapping_add(last.0).wrapping_add(ROUND_TIP);
        let [low, _] = sum.to_le_bytes();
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BabyPicture {
    WithRidley,
    Separate,
}

impl From<bool> for BabyPicture {
    fn from(with_ridley: bool) -> Self {
        if with_ridley {
            Self::WithRidley
        } else {
            Self::Separate
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FightPictureOrder {
    pub opportunity: RoomLayerOrder,
    pub baby: BabyPicture,
}

impl FightPictureStage {
    #[must_use]
    pub const fn order(self) -> FightPictureOrder {
        let (opportunity, baby) = match self {
            Self::BeforeOrdinaryAnimation => (RoomLayerOrder::Before, BabyPicture::WithRidley),
            Self::Fighting => (RoomLayerOrder::After, BabyPicture::WithRidley),
            Self::Getaway => (RoomLayerOrder::After, BabyPicture::Separate),
        };
        FightPictureOrder { opportunity, baby }
    }
}
