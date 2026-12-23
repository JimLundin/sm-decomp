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
        if self.background.as_slice().len() != BACKGROUND_TILES
            || self
                .background
                .as_slice()
                .iter()
                .any(|tile| tile.0.iter().flatten().any(|&pixel| pixel > 3))
        {
            return Err(super::InvalidContent::StandardBackground);
        }
        if self.sprites.as_slice().len() != OBJECT_TILES || !self.sprites.fits_4bpp() {
            Err(super::InvalidContent::StandardSprites)
        } else {
            Ok(())
        }
    }
}
