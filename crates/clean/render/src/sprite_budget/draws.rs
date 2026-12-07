use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Pieces(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Placing {
    Wrapping,
    Capped,
    Lone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Draw {
    Wrapping(Pieces),
    Capped(Pieces),
    Lone,
}

impl Draw {
    #[must_use]
    pub const fn placing(self) -> Placing {
        match self {
            Self::Wrapping(_) => Placing::Wrapping,
            Self::Capped(_) => Placing::Capped,
            Self::Lone => Placing::Lone,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SlotsUsed(pub u16);

impl SlotsUsed {
    pub const NONE: Self = Self(0);
}
