use crate::assets::art::AffineTileIndex;
use crate::assets::art::{Cell, TileSheet};
use crate::spritemap::Spritemap;
pub use render::Colour;
pub use render::colour_effects::{ColourEffect, ColourEffectRef, EffectContent};
pub use scenes::zebes::content::{
    CaptionContent, CaptionHolds, DrawingPages, PageRefs, PaletteRef, PixelPoint, PlacedPicture,
    PlanetPictures, SpriteGraphicsRef, SpritePictureRef, StarField, TileGraphicsRef, TileMapRef,
    ZebesScene,
};

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Zebes {
    pub scene: ZebesScene,
    pub ship_map: Vec<AffineTileIndex>,
    pub flat_map: Vec<Cell>,
    pub zebes_tiles: TileSheet,
    pub pictures: Vec<(SpritePictureRef, Spritemap)>,
    pub effects: EffectContent,
    pub navigation_light: ColourEffectRef,
}
