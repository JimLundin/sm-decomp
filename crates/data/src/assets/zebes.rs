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

pub type Zebes = super::Scene<ZebesScene, Art>;

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct Art {
    pub ship_map: Vec<AffineTileIndex>,
    pub flat_map: Vec<Cell>,
    pub zebes_tiles: TileSheet,
    pub pictures: Vec<(SpritePictureRef, Spritemap)>,
    pub effects: EffectContent,
    pub navigation_light: ColourEffectRef,
}

impl Art {
    pub fn validate(&self) -> Result<(), super::InvalidContent> {
        if self.flat_map.len() != 32 * 32
            || self.ship_map.len() != super::explosion::AFFINE_DRAWING_CELLS
        {
            Err(super::InvalidContent::ZebesMap)
        } else {
            self.zebes_tiles
                .check_layout(
                    super::explosion::SCENE_SHEET_TILES,
                    super::art::TileFormat::Indexed4,
                )
                .map_err(|_| super::InvalidContent::ZebesTiles)
        }
    }
}

impl Zebes {
    pub(super) fn validate(&self) -> Result<(), super::InvalidContent> {
        self.art.validate()?;
        let planet = &self.scene.planet;
        let caption = &self.scene.caption;
        let mut required = [planet.planet, caption.english]
            .into_iter()
            .chain(caption.japanese)
            .chain(planet.star_fields.values().copied());
        let missing = |placement: &PlacedPicture| {
            let mut matches = self
                .art
                .pictures
                .iter()
                .filter(|(id, _)| *id == placement.picture);
            !matches!(matches.next(), Some((_, art)) if !art.entries.is_empty())
                || matches.next().is_some()
        };
        match required.find(missing) {
            Some(placed) => Err(super::InvalidContent::ZebesPicture(placed.picture)),
            None => Ok(()),
        }
    }
}
