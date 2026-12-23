use crate::assets::art::TileSheet;

pub const BACKGROUND_TILES: usize = 512;
pub const OBJECT_TILES: usize = 368;
pub const BEAM_TILES: usize = 8;

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct Graphics {
    pub background: TileSheet,
    pub sprites: TileSheet,
    pub fills: Fills,
}

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct Fills {
    pub top_band: types::Picture,
    pub first_blank: types::Picture,
    pub second_blank: types::Picture,
}

impl Graphics {
    pub fn validate(&self) -> Result<(), super::InvalidContent> {
        self.background
            .check_layout(BACKGROUND_TILES, super::art::TileFormat::Indexed2)
            .map_err(|_| super::InvalidContent::StandardBackground)?;
        self.sprites
            .check_layout(OBJECT_TILES, super::art::TileFormat::Indexed4)
            .map_err(|_| super::InvalidContent::StandardSprites)
    }
}
