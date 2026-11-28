//! What content supplies to the load: the graphics' lengths, the readable sprite graphics source
//! and the three fill tiles.

use enum_map::{Enum, EnumMap};
use types::Picture;
use types::landing_load::{Bytes, UploadContent};

/// A tile the load fills the prepared maps with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum)]
pub enum FillTile {
    /// The tile of the first map's top band.
    TopBand,
    /// The blank tile of the first map.
    FirstBlank,
    /// The blank tile of the second map.
    SecondBlank,
}

/// The content the load reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LandingContent {
    /// Each upload's length.
    pub lengths: EnumMap<UploadContent, Bytes>,
    /// How much of the sprite graphics source is readable. Progress past it is outside the
    /// model (Spec: `LoadProgresses`, the Boundary).
    pub readable_sprites: Bytes,
    /// The fill tiles.
    pub fills: EnumMap<FillTile, Picture>,
}
