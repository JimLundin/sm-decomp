use crate::assets::art::TileSheet;
use render::Palette;
pub use render::SpriteSet;
use render::colour_effects::EffectContent;
pub use render::plane::{PlaneAngle, PlaneZoom};
pub use render::sprite::SpriteFigure;
pub use scenes::flight::state::{
    Drift, Drifter, Keystroke, LabelPlace, RushSpeed, Scene, SceneSetup, SceneTurn,
    SpriteColourRows, SpriteLooks, SpritePlacement, SpriteWrap, TypedLetter, VortexLook,
    WholePlace,
};

pub type CeresFlight = super::Scene<Scene, Art>;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Art {
    pub sprite_tiles: TileSheet,
    pub palette: Palette,
    pub effects: EffectContent,
}

impl Art {
    pub fn validate(&self, turn: &SceneTurn) -> Result<(), super::InvalidContent> {
        if !super::explosion::STATION_SPRITE_LAYOUT.can_accept(&self.sprite_tiles) {
            Err(super::InvalidContent::FlightTiles)
        } else if turn.engine_accent == turn.navigation_light
            || !self.effects.contains_key(&turn.engine_accent)
            || !self.effects.contains_key(&turn.navigation_light)
        {
            Err(super::InvalidContent::FlightEffects)
        } else {
            Ok(())
        }
    }
}
