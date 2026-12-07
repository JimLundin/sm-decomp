use enum_map::Enum;
use serde::{Deserialize, Serialize};

const REFERENCE_HELMET_TURN: u8 = 57;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LoadStep {
    Step0,
    Step1,
    Step2,
    Step3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum Slot {
    First,
    Second,
    Third,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MenuItem {
    File(Slot),
    Copy,
    Clear,
    Exit,
}

impl MenuItem {
    pub const TOP_TO_BOTTOM: [Self; 6] = [
        Self::File(Slot::First),
        Self::File(Slot::Second),
        Self::File(Slot::Third),
        Self::Copy,
        Self::Clear,
        Self::Exit,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CopyAndClear {
    Offered,
    NotOffered,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HelmetTurn(u8);

impl HelmetTurn {
    pub const REFERENCE: Self = Self(REFERENCE_HELMET_TURN);

    #[must_use]
    pub const fn new(frames: u8) -> Option<Self> {
        if frames == 0 {
            None
        } else {
            Some(Self(frames))
        }
    }

    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct TurnLeft(u8);

impl TurnLeft {
    #[must_use]
    pub const fn new(frames: u8) -> Option<Self> {
        if frames == 0 {
            None
        } else {
            Some(Self(frames))
        }
    }

    #[must_use]
    pub const fn whole(turn: HelmetTurn) -> Self {
        Self(turn.0)
    }

    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }

    #[must_use]
    pub const fn counted_down(self) -> Option<Self> {
        Self::new(self.0.saturating_sub(1))
    }
}

impl TryFrom<u8> for TurnLeft {
    type Error = &'static str;

    fn try_from(frames: u8) -> Result<Self, Self::Error> {
        Self::new(frames).ok_or("a helmet's turn left must be 1 to 255 frames")
    }
}

impl From<TurnLeft> for u8 {
    fn from(left: TurnLeft) -> Self {
        left.get()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WayOut {
    OptionsBegin,
    TitleReturns,
    CopyBegins,
    ClearBegins,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MenuPhase {
    LoadEnding,
    Brightening,
    Choosing,
    Confirming { chosen: Slot, turn_left: TurnLeft },
    Leaving,
    Out(WayOut),
}
