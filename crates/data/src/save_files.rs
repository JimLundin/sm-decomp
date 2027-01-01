use serde::{Deserialize, Serialize};

pub const MARK_BYTES: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompletionMark(pub [u8; MARK_BYTES]);

pub const MAP_AREAS: usize = 6;
pub const PACKED_BYTES: usize = 327;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    pub completed: CompletionMark,
    pub incomplete: CompletionMark,
    pub projection: [Vec<u8>; MAP_AREAS],
}
