use crate::assets::art::{AffineTileIndex, SheetLayout, TILE_SIDE, TileFormat, TileSheet};
pub use render::SpriteSet;
use render::colour_effects::EffectContent;
pub use render::sprite::SpriteFigure;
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

pub const STATION_PLANE_LAYOUT: SheetLayout = SheetLayout::new(
    AFFINE_PAGE_CELLS / (TILE_SIDE * TILE_SIDE),
    TileFormat::Unrestricted,
);
pub const STATION_SPRITE_LAYOUT: SheetLayout =
    SheetLayout::new(SCENE_SHEET_TILES, TileFormat::Indexed4);

impl StationMap {
    #[must_use]
    pub const fn is_within_page(&self) -> bool {
        self.drawing.len() <= AFFINE_PAGE_CELLS
    }
}

impl Art {
    pub(crate) fn validate(&self) -> Result<(), super::InvalidContent> {
        if !self.station_map.is_within_page()
            || self.ship_front.len() != AFFINE_DRAWING_CELLS
            || self.empty_map.len() != AFFINE_DRAWING_CELLS
        {
            Err(super::InvalidContent::StationMap)
        } else {
            self.validate_tiles()
        }
    }

    fn validate_tiles(&self) -> Result<(), super::InvalidContent> {
        if STATION_PLANE_LAYOUT.can_accept(&self.plane_tiles)
            && STATION_SPRITE_LAYOUT.can_accept(&self.sprite_tiles)
        {
            Ok(())
        } else {
            Err(super::InvalidContent::StationTiles)
        }
    }
}
