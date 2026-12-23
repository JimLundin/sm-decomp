use crate::assets::art::{AffineTileIndex, TileSheet};
use render::colour_effects::EffectContent;
pub use render::sprite::{SpriteColourRow, SpriteFigure};
pub use render::{Colour, Palette};
pub use scenes::explosion::state::{
    ArtSet, AsteroidContent, AsteroidField, BackdropContent, BackdropFrame, Burst, BurstGroup,
    BurstId, BurstShow, BurstTrack, DrawingReference, ExplosionScene, ExplosionStage,
    ExplosionState, MapDrawing, PictureAge, PictureColours, PlaneView, SkyContent, SpacePalette,
    SpriteDrawing, StationFlashStyle,
};
pub use types::Pair;

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct StationMap {
    pub drawing: Vec<AffineTileIndex>,
    pub outside: AffineTileIndex,
}

pub type Station = super::Scene<ExplosionScene, Art>;

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct Art {
    pub station_map: StationMap,
    pub ship_front: Vec<AffineTileIndex>,
    pub empty_map: Vec<AffineTileIndex>,
    pub plane_tiles: TileSheet,
    pub sprite_tiles: TileSheet,
    pub palette: Palette,
    pub effects: EffectContent,
}

pub const AFFINE_PAGE_CELLS: usize = 128 * 128;
pub const AFFINE_DRAWING_CELLS: usize = 32 * 24;
pub const SCENE_SHEET_TILES: usize = 512;

impl Art {
    pub(crate) fn validate(&self) -> Result<(), super::InvalidContent> {
        use super::art::TILE_SIDE;
        if self.station_map.drawing.len() > AFFINE_PAGE_CELLS
            || self.ship_front.len() != AFFINE_DRAWING_CELLS
            || self.empty_map.len() != AFFINE_DRAWING_CELLS
        {
            return Err(super::InvalidContent::StationMap);
        }
        if self.plane_tiles.as_slice().len() != AFFINE_PAGE_CELLS / (TILE_SIDE * TILE_SIDE)
            || self.sprite_tiles.as_slice().len() != SCENE_SHEET_TILES
            || !self.sprite_tiles.fits_4bpp()
        {
            Err(super::InvalidContent::StationTiles)
        } else {
            Ok(())
        }
    }
}
