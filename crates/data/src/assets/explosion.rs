use render::colour_effects::EffectContent;
pub use render::{Colour, Palette};
pub use scenes::explosion::state::*;
pub use types::Pair;

use crate::spritemap::Spritemap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Station {
    pub scene: ExplosionScene,
    pub station_map: Vec<u8>,
    pub ship_front: Vec<u8>,
    pub ship_back: Vec<u8>,
    pub empty_map: Vec<u8>,
    pub plane_tiles: Vec<u8>,
    pub sprite_tiles: Vec<u8>,
    pub drawings: Vec<(DrawingReference, Spritemap)>,
    pub colours: Vec<(PictureColours, u8)>,
    pub palette: Palette,
    pub effects: EffectContent,
}
