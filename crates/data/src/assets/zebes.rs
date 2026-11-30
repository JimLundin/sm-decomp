use crate::spritemap::Spritemap;
pub use types::Colour;
pub use types::colour_effects::{
    BrokenContent, ColourEffect, ColourEffectRef, ColourSample, EffectContent, EffectEnd,
};
pub use types::zebes::{
    CaptionContent, CaptionHolds, DrawingPages, PageRefs, PaletteRef, PixelPoint, PlacedPicture,
    PlanetPictures, SpriteGraphicsRef, SpritePictureRef, StarField, TileGraphicsRef, TileMapRef,
    ZebesScene,
};

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Zebes {
    pub scene: ZebesScene,
    pub ship_map: Vec<u8>,
    pub ship_tiles: Vec<u8>,
    pub flat_map: Vec<u16>,
    pub zebes_tiles: Vec<u16>,
    pub pictures: Vec<(SpritePictureRef, Spritemap)>,
    pub effects: EffectContent,
    pub navigation_light: ColourEffectRef,
}
