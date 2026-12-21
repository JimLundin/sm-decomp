pub mod picture;
pub mod ribs;
pub mod wings;

use serde::{Deserialize, Serialize};
use types::{bounded::Bounded, bounded_quantity};

const LAST_WING_BEAT: u16 = 9;
pub const WING_BEATS: usize = WingBeat::COUNT;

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
