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

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct StationMap {
    pub drawing: Vec<AffineTileIndex>,
    pub outside: AffineTileIndex,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Station {
    pub scene: ExplosionScene,
    pub station_map: StationMap,
    pub ship_front: Vec<AffineTileIndex>,
    pub empty_map: Vec<AffineTileIndex>,
    pub plane_tiles: TileSheet,
    pub sprite_tiles: TileSheet,
    pub palette: Palette,
    pub effects: EffectContent,
}
