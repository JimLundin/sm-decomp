//! Imported pages, sprite maps and colour samples for the flight to Zebes.

use crate::spritemap::Spritemap;
pub use types::Colour;
pub use types::colour_effects::{
    ColourEffect, ColourSample, EffectContent, EffectEnd, SampleDuration,
};
pub use types::zebes::{
    CaptionContent, CaptionHolds, ColourEffectRef, DrawingPages, PageRefs, PaletteRef, PixelPoint,
    PlacedPicture, PlanetPictures, SpriteGraphicsRef, SpritePictureRef, StarField, TileGraphicsRef,
    TileMapRef, ZebesScene,
};

/// The flight's scene and the content its consumers resolve.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Zebes {
    /// Scene-facing typed references and placement data.
    pub scene: ZebesScene,
    /// The newly installed rear of the ship, in Mode 7 map-cell order.
    pub ship_map: Vec<u8>,
    /// The shared Mode 7 graphics inherited from the station scene.
    pub ship_tiles: Vec<u8>,
    /// The newly installed flat page, in native tilemap words.
    pub flat_map: Vec<u16>,
    /// The newly installed 4bpp graphics shared by the flat page and sprites.
    pub zebes_tiles: Vec<u16>,
    /// Sprite pictures in compositing order.
    pub pictures: Vec<(SpritePictureRef, Spritemap)>,
    /// The colour effects: the gunship's accent, the caption's fades and the station's
    /// navigation light, by the reference a request names each with.
    pub effects: EffectContent,
    /// The station's navigation light, which the explosion scene's light requests will name.
    pub navigation_light: ColourEffectRef,
}
