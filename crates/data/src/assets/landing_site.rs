use crate::assets::art::{SheetLayout, TileFormat, TileSheet};

pub const BACKGROUND_TILES: usize = 512;
pub const OBJECT_TILES: usize = 368;
pub const BEAM_TILES: usize = 8;

const BACKGROUND_LAYOUT: SheetLayout = SheetLayout::new(BACKGROUND_TILES, TileFormat::Indexed2);
pub const OBJECT_LAYOUT: SheetLayout = SheetLayout::new(OBJECT_TILES, TileFormat::Indexed4);
pub const BEAM_LAYOUT: SheetLayout = SheetLayout::new(BEAM_TILES, TileFormat::Indexed4);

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
        if BACKGROUND_LAYOUT.can_accept(&self.background) {
            self.validate_sprites()
        } else {
            Err(super::InvalidContent::StandardBackground)
        }
    }

    fn validate_sprites(&self) -> Result<(), super::InvalidContent> {
        if OBJECT_LAYOUT.can_accept(&self.sprites) {
            Ok(())
        } else {
            Err(super::InvalidContent::StandardSprites)
        }
    }
}
