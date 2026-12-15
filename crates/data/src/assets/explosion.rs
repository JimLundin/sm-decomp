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
pub struct Station {
    pub scene: ExplosionScene,
    pub station_map: Vec<u8>,
    pub ship_front: Vec<u8>,
    pub ship_back: Vec<u8>,
    pub empty_map: Vec<u8>,
    pub plane_tiles: Vec<u8>,
    pub sprite_tiles: Vec<u8>,
    pub palette: Palette,
    pub effects: EffectContent,
}
