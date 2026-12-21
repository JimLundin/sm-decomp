use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Travel {
    #[default]
    WithFacing,
    Backwards,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct TurnsRound {
    pub skid: Travel,
    pub moonwalk: Travel,
    pub push: Travel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlacementY(pub u16);

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Ascent {
    #[default]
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
