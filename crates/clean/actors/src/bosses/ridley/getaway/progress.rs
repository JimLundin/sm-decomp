use core::num;

use serde::{Deserialize, Serialize};

use types::Pair;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Push {
    Aside,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlybyBabyBeat {
    First,
    ToThird,
    Third,
    ToFirst,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, enum_map::Enum, Serialize, Deserialize)]
pub enum FlybyWingBeat {
    First,
    Second,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlybyBeats {
    pub baby: FlybyBabyBeat,
    pub wings: FlybyWingBeat,
}

impl FlybyBeats {
    pub const START: Self = Self {
        baby: FlybyBabyBeat::First,
        wings: FlybyWingBeat::First,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlybyTurn(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlybyProgress {
    pub shown: num::NonZeroUsize,
    pub scroll: Pair<i16>,
    pub turn: FlybyTurn,
    pub beats: FlybyBeats,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GetawayState {
    GetawayReady(FlybyBeats),
    FlyingPast(FlybyProgress),
    WarningReady,
}
