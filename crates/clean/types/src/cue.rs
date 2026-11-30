use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CueKey(u16);

impl CueKey {
    pub const FOOTSTEP: Self = Self(0);
    pub const SPIN: Self = Self(1);
    pub const END_SPIN: Self = Self(2);
    pub const LAND: Self = Self(3);
    pub const BEAM: Self = Self(4);
    pub const SAMUS_SILENCE: Self = Self(5);
    pub const BACKGROUND_SILENCE: Self = Self(6);
    pub const DOOR: Self = Self(7);
    pub const SHAFT_EXPLOSION: Self = Self(8);

    #[must_use]
    pub const fn new(identity: u16) -> Self {
        Self(identity)
    }
}

crate::bounded_quantity! {
    pub struct Allowance(Bounded<u8, 1, 15>) as u8;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offer {
    pub cue: CueKey,
    pub allowance: Allowance,
}
