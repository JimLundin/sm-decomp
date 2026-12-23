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
            Err(super::InvalidContent::StationMap)
        } else {
            let tiles_fault = |_| super::InvalidContent::StationTiles;
            self.plane_tiles
                .check_layout(
                    AFFINE_PAGE_CELLS / (TILE_SIDE * TILE_SIDE),
                    super::art::TileFormat::Unrestricted,
                )
                .map_err(tiles_fault)?;
            self.sprite_tiles
                .check_layout(SCENE_SHEET_TILES, super::art::TileFormat::Indexed4)
                .map_err(tiles_fault)
        }
    }
}
