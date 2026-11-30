use enum_map::{Enum, EnumMap};
use types::Picture;
use types::landing_load::{Bytes, UploadContent};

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
