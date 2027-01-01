use crate::assets::art::{Cell, TileRef, TileSheet};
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
use std::collections::BTreeMap;
use types::program::Step;

pub type CeresFlight = super::Scene<Scene, Art>;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Art {
    pub sprite_tiles: TileSheet,
    pub letters: BTreeMap<char, Cell>,
    pub palette: Palette,
    pub effects: EffectContent,
}

impl Art {
    pub fn validate(&self, scene: &Scene) -> Result<(), super::InvalidContent> {
        let turn = &scene.turn;
        if !super::explosion::STATION_SPRITE_LAYOUT.can_accept(&self.sprite_tiles) {
            Err(super::InvalidContent::FlightTiles)
        } else if turn.engine_accent == turn.navigation_light
            || !self.effects.contains_key(&turn.engine_accent)
            || !self.effects.contains_key(&turn.navigation_light)
        {
            Err(super::InvalidContent::FlightEffects)
        } else {
            self.validate_label(scene)
        }
    }

    fn validate_label(&self, scene: &Scene) -> Result<(), super::InvalidContent> {
        for letter in scene.label.steps().iter().filter_map(shown_letter) {
            self.validate_letter(letter)?;
        }
        Ok(())
    }

    fn validate_letter(&self, letter: char) -> Result<(), super::InvalidContent> {
        let &cell = self
            .letters
            .get(&letter)
            .ok_or(super::InvalidContent::FlightLetter)?;
        let TileRef(tile) = cell.tile;
        if usize::from(tile) >= self.sprite_tiles.as_slice().len()
            || Cell::from_tilemap_word(cell.tilemap_word()) != cell
        {
            Err(super::InvalidContent::FlightLetter)
        } else {
            Ok(())
        }
    }
}

const fn shown_letter(step: &Step<types::program::clip::Clip<Keystroke>>) -> Option<char> {
    let Step::Show {
        shows: Keystroke::Letter(glyph),
        ..
    } = step
    else {
        return None;
    };
    Some(glyph.letter)
}
