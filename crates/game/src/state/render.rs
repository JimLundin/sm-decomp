//! Pure render coordinates independent of mutable room gameplay.

use serde::{Deserialize, Serialize};

/// A layer or background corner in 16-pixel blocks.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BlockPoint {
    /// Column.
    pub x: u16,
    /// Row.
    pub y: u16,
}
