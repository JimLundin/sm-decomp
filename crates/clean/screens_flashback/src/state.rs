use enum_map::{Enum, EnumMap};
use serde::{Deserialize, Serialize};

use types::{Fixed, Pair, Parity, Px};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub struct HoldBeats(u16);

impl HoldBeats {
    #[must_use]
    pub const fn new(beats: u16) -> Option<Self> {
        if beats >= 1 { Some(Self(beats)) } else { None }
    }

    #[must_use]
    pub const fn of<const BEATS: u16>() -> Self {
        const { assert!(BEATS >= 1, "a hold lasts at least one beat") };
        Self(BEATS)
    }

    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }

    #[must_use]
    pub const fn counted_down(self) -> Option<Self> {
        Self::new(self.0.saturating_sub(1))
    }
}

impl TryFrom<u16> for HoldBeats {
    type Error = &'static str;

    fn try_from(beats: u16) -> Result<Self, Self::Error> {
        Self::new(beats).ok_or("a live hold lasts at least one beat")
    }
}

impl From<HoldBeats> for u16 {
    fn from(hold: HoldBeats) -> Self {
        hold.get()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Animation<S> {
    pub step: S,
    pub hold: HoldBeats,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum BreathStep {
    First,
    Second,
    Third,
    Fourth,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum RingStep {
    FormingFirst,
    FormingSecond,
    FormingThird,
    MovingFirst,
    MovingSecond,
    MovingThird,
    MovingFourth,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum BurstStep {
    Waiting,
    First,
    Second,
    Third,
    Fourth,
    Fifth,
    Sixth,
    Blank,
}

const LONGEST_FLASH: u8 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct FlashBeats(u8);

impl FlashBeats {
    pub const NONE: Self = Self(0);
    pub const FULL: Self = Self(LONGEST_FLASH);

    #[must_use]
    pub const fn new(beats: u8) -> Option<Self> {
        if beats <= LONGEST_FLASH {
            Some(Self(beats))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }

    #[must_use]
    pub const fn parity(self) -> Parity {
        if self.0 & 1 == 0 {
            Parity::Even
        } else {
            Parity::Odd
        }
    }

    #[must_use]
    pub const fn spent(self) -> Self {
        Self(self.0.saturating_sub(1))
    }
}

impl TryFrom<u8> for FlashBeats {
    type Error = &'static str;

    fn try_from(beats: u8) -> Result<Self, Self::Error> {
        Self::new(beats).ok_or("a flash lasts 0 to 8 beats")
    }
}

impl From<FlashBeats> for u8 {
    fn from(flash: FlashBeats) -> Self {
        flash.get()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PriorHits(pub u8);

impl PriorHits {
    pub const NONE: Self = Self(0);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShakeBeats(pub u16);

impl ShakeBeats {
    pub const NONE: Self = Self(0);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BrainPhase {
    Endures { hits: PriorHits },
    Shaking { elapsed: ShakeBeats },
    Returning,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Brain {
    pub phase: BrainPhase,
    pub flash: FlashBeats,
    pub breath: Animation<BreathStep>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum RingPair {
    First,
    Second,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PairSchedule {
    pub pair: RingPair,
    pub hold: HoldBeats,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum RingPath {
    FirstToward,
    FirstAcross,
    SecondToward,
    SecondAcross,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct DrawRank(pub u8);

impl DrawRank {
    pub const FOREMOST: Self = Self(0);

    #[must_use]
    pub const fn behind(self) -> Self {
        Self(self.0.wrapping_add(1))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ring {
    pub position: Pair<Fixed>,
    pub clip: Animation<RingStep>,
    pub rank: DrawRank,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum BurstPlace {
    Near,
    Low,
    High,
    Centre,
    UpperRight,
    LowerLeft,
    UpperLeft,
    LowerRight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Burst {
    pub at: Pair<Px>,
    pub clip: Animation<BurstStep>,
    pub rank: DrawRank,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PendingStart {
    Pending,
    Clear,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomBackgroundY(pub i16);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EncounterState {
    pub start: PendingStart,
    pub background_y: RoomBackgroundY,
    pub brain: Option<Brain>,
    pub next_pair: Option<PairSchedule>,
    pub rings: EnumMap<RingPath, Option<Ring>>,
    pub bursts: EnumMap<BurstPlace, Option<Burst>>,
}

impl EncounterState {
    #[must_use]
    pub fn before_encounter(background_y: RoomBackgroundY) -> Self {
        Self {
            start: PendingStart::Clear,
            background_y,
            brain: None,
            next_pair: None,
            rings: EnumMap::default(),
            bursts: EnumMap::default(),
        }
    }
}
