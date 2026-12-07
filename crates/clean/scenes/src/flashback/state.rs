use enum_map::{Enum, EnumMap};
use serde::{Deserialize, Serialize};

use types::bounded::Bounded;
use types::{Fixed, Pair, Parity, Px, bounded_quantity};

bounded_quantity! {
    pub struct HoldBeats(Bounded<u16, 1, LONGEST_HOLD>) as u16;
}

impl HoldBeats {
    #[must_use]
    pub const fn of<const BEATS: u16>() -> Self {
        Self(Bounded::constant::<BEATS>())
    }

    #[must_use]
    pub const fn counted_down(self) -> Option<Self> {
        Self::admitted(self.0.predecessor())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClipProgress<S> {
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

const LONGEST_HOLD: u16 = u16::MAX;
const LONGEST_FLASH: u16 = 8;

bounded_quantity! {
    pub struct FlashBeats(Bounded<u8, 0, LONGEST_FLASH>) as u8;
}

impl FlashBeats {
    pub const NONE: Self = Self(Bounded::LOWEST);
    pub const FULL: Self = Self(Bounded::HIGHEST);

    #[must_use]
    pub const fn parity(self) -> Parity {
        if self.get() & 1 == 0 {
            Parity::Even
        } else {
            Parity::Odd
        }
    }

    #[must_use]
    pub const fn spent(self) -> Self {
        Self(self.0.saturating_predecessor())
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
    pub breath: ClipProgress<BreathStep>,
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
    pub clip: ClipProgress<RingStep>,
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
pub struct FlashbackBurst {
    pub at: Pair<Px>,
    pub clip: ClipProgress<BurstStep>,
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
    pub bursts: EnumMap<BurstPlace, Option<FlashbackBurst>>,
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
