pub mod picture;
pub mod ribs;
pub mod wings;

use serde::{Deserialize, Serialize};
use types::{bounded::Bounded, bounded_quantity};

const LAST_WING_BEAT: u16 = 9;
pub const WING_BEATS: usize = {
    let mut bytes = 0_usize.to_le_bytes();
    let [low, high, ..] = &mut bytes;
    [*low, *high] = LAST_WING_BEAT.to_le_bytes();
    usize::from_le_bytes(bytes).strict_add(1)
};

bounded_quantity! {
    pub struct WingBeat(Bounded<u8, 0, LAST_WING_BEAT>) as u8;
}

impl WingBeat {
    pub(super) fn advance(self) -> Self {
        Self(self.0.successor().unwrap_or(Bounded::LOWEST))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RibLook {
    Closed,
    PartlyOpen,
    Wide,
}
