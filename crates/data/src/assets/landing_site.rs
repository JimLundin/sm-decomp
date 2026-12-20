use crate::assets::art::TileSheet;

pub const BACKGROUND_TILES: usize = 512;
pub const OBJECT_TILES: usize = 368;

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Graphics {
    pub background: TileSheet,
    pub sprites: TileSheet,
    pub fills: Fills,
}

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fills {
    pub top_band: u16,
    pub first_blank: u16,
    pub second_blank: u16,
}
