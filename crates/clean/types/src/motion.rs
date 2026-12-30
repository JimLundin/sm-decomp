use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Travel {
    WithFacing,
    Backwards,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TurnsRound {
    pub skid: Travel,
    pub moonwalk: Travel,
    pub push: Travel,
}

impl Default for TurnsRound {
    fn default() -> Self {
        Self {
            skid: Travel::WithFacing,
            moonwalk: Travel::WithFacing,
            push: Travel::WithFacing,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlacementY(pub u16);

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Ascent {
    NotRising,
    Rising,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MotionOutputs {
    pub placed: Option<PlacementY>,
    pub turns: TurnsRound,
    pub leap: Travel,
    pub ascent: Ascent,
}
