use enum_map::{Enum, EnumMap};
use types::Picture;

use crate::landing_load::state::{Bytes, UploadContent};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum)]
pub enum FillTile {
    TopBand,
    FirstBlank,
    SecondBlank,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LandingContent {
    pub lengths: EnumMap<UploadContent, Bytes>,
    pub readable_sprites: Bytes,
    pub fills: EnumMap<FillTile, Picture>,
}
