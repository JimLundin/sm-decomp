use serde::{Deserialize, Serialize};
use types::bounded_quantity;

bounded_quantity! {
    pub struct WingBeat(Bounded<u8, 0, 9>) as u8;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RibLook {
    Closed,
    PartlyOpen,
    Wide,
}
