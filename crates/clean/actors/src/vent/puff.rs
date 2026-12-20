use enum_map::Enum;
use serde::{Deserialize, Serialize};
use types::bounded::Bounded;
use types::bounded_quantity;

const LAST_PUFF_FIGURE: u16 = 7;
pub const PUFF_FIGURES: usize = {
    let mut bytes = 0_usize.to_le_bytes();
    let [low, high, ..] = &mut bytes;
    [*low, *high] = LAST_PUFF_FIGURE.to_le_bytes();
    usize::from_le_bytes(bytes)
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
pub enum VentFacing {
    Down,
    Left,
    Right,
    Up,
}

bounded_quantity! {
    pub struct PuffFigure(Bounded<u8, 1, LAST_PUFF_FIGURE>) as u8;
}

impl PuffFigure {
    pub const FIRST: Self = Self(Bounded::LOWEST);

    pub(crate) fn index(self) -> usize {
        usize::from(self.get().strict_sub(Self::FIRST.get()))
    }
}
