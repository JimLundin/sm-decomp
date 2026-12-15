use crate::spritemap::Spritemap;
pub use render::{Colour, ROW_COLOURS, RowColours};

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Scene {
    pub brain: [Spritemap; 3],
    pub ring: [Spritemap; 3],
    pub small_burst: [Spritemap; 6],
    pub large_burst: [Spritemap; 6],
    pub normal_boss: RowColours,
}
