use serde::{Deserialize, Serialize};
use types::bounded::Bounded;
use types::bounded_quantity;
use types::file_select::Slot;

const LONGEST_HELMET_TURN: u16 = 255;
const REFERENCE_HELMET_TURN: u16 = 57;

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

bounded_quantity! {
    pub struct HelmetTurn(Bounded<u8, 1, LONGEST_HELMET_TURN>) as u8;
}

impl HelmetTurn {
    pub const REFERENCE: Self = Self(Bounded::constant::<REFERENCE_HELMET_TURN>());
}

bounded_quantity! {
    pub struct TurnLeft(Bounded<u8, 1, LONGEST_HELMET_TURN>) as u8;
}

impl TurnLeft {
    #[must_use]
    pub const fn whole(HelmetTurn(turn): HelmetTurn) -> Self {
        Self(turn)
    }

    #[must_use]
    pub const fn counted_down(self) -> Option<Self> {
        Self::admitted(self.0.predecessor())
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
