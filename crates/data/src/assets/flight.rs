use crate::assets::art::TileSheet;
use render::Palette;
pub use render::SpriteSet;
use render::colour_effects::{ColourEffectRef, EffectContent};
pub use render::plane::{PlaneAngle, PlaneZoom};
pub use render::sprite::SpriteFigure;
pub use scenes::flight::state::{
    Drift, Drifter, Keystroke, LabelPlace, RushSpeed, Scene, SceneSetup, SceneTurn,
    SpriteColourRows, SpriteLooks, SpritePlacement, SpriteWrap, TypedLetter, VortexLook,
    WholePlace,
};

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Art {
    pub sprite_tiles: TileSheet,
    pub palette: Palette,
    pub engine_accent: ColourEffectRef,
    pub navigation_light: ColourEffectRef,
    pub effects: EffectContent,
}

impl Art {
    pub(super) fn validate(&self) -> Result<(), super::InvalidContent> {
        if !super::explosion::STATION_SPRITE_LAYOUT.can_accept(&self.sprite_tiles) {
            Err(super::InvalidContent::FlightTiles)
        } else if self.engine_accent == self.navigation_light
            || !self.effects.contains_key(&self.engine_accent)
            || !self.effects.contains_key(&self.navigation_light)
        {
            Err(super::InvalidContent::FlightEffects)
        } else {
            Ok(())
        }
    }
}
