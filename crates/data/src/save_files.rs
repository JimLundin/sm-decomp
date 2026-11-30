//! The data the save-file codec needs from the cartridge.

use serde::{Deserialize, Serialize};
pub use types::save_files::{CompletionMark, MARK_BYTES};

/// Number of world areas in the packed map.
pub const MAP_AREAS: usize = 6;
/// Number of selected map bytes in a save file.
pub const PACKED_BYTES: usize = 327;

/// Completion marks and packed map order.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    /// Mark written after a save completes.
    pub completed: CompletionMark,
    /// Mark written at the start of a save.
    pub incomplete: CompletionMark,
    /// Map byte indices for each area, in packed order.
    pub projection: [Vec<u8>; MAP_AREAS],
}
