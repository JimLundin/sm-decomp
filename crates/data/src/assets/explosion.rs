//! The station, sprite drawings and navigation light installed after the elevator blacks out.

use types::colour_effects::EffectContent;
use types::zebes::ColourEffectRef;
pub use types::{Pair, explosion::*};

use crate::spritemap::Spritemap;

/// Player-ROM content addressed by the cinematic's typed drawing and effect requests.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Station {
    /// The content read by the clean scene.
    pub scene: ExplosionScene,
    /// Mode 7 map cells at the station and ship views.
    pub station_map: Vec<u8>,
    /// Front, back and transparent lower half of the gunship.
    pub ship_front: Vec<u8>,
    /// Rear of the ship, retained for the flight.
    pub ship_back: Vec<u8>,
    /// Transparent map placed below the gunship.
    pub empty_map: Vec<u8>,
    /// The shared affine graphics.
    pub plane_tiles: Vec<u8>,
    /// The space sprite tiles after the common tiles have been installed over them.
    pub sprite_tiles: Vec<u8>,
    /// Sprite pictures named by the scene's drawing references.
    pub drawings: Vec<(DrawingReference, Spritemap)>,
    /// The colour group each of the scene's picture colours names.
    pub colours: Vec<(PictureColours, u8)>,
    /// Initial colours.
    pub palette: [u16; 256],
    /// The colour effects the scene starts: the navigation light.
    pub effects: EffectContent,
    /// The colour effect reference the scene's navigation light names.
    pub navigation_light: ColourEffectRef,
}
