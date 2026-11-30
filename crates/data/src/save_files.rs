use serde::{Deserialize, Serialize};
pub use types::save_files::{CompletionMark, MARK_BYTES};

pub const MAP_AREAS: usize = 6;
pub const PACKED_BYTES: usize = 327;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    pub completed: CompletionMark,
    pub incomplete: CompletionMark,
    pub projection: [Vec<u8>; MAP_AREAS],
}
