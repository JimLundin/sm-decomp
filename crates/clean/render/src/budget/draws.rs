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

    #[must_use]
    pub const fn pieces(self) -> Pieces {
        match self {
            Self::Wrapping(pieces) | Self::Capped(pieces) => pieces,
            Self::Lone => Pieces(1),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SlotsUsed(pub u16);

impl SlotsUsed {
    pub const NONE: Self = Self(0);

    /// How many sprite slots are used.
    #[must_use]
    pub const fn count(self) -> u16 {
        self.0
    }
}
