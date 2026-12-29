use crate::assets::art::AffineTileIndex;
use crate::assets::art::{Cell, SheetLayout, TileFormat, TileSheet};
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
pub struct PictureBinding {
    pub picture: SpritePictureRef,
    pub map: Spritemap,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct Art {
    pub ship_map: Vec<AffineTileIndex>,
    pub flat_map: Vec<Cell>,
    pub zebes_tiles: TileSheet,
    pub pictures: Vec<PictureBinding>,
    pub effects: EffectContent,
    pub navigation_light: ColourEffectRef,
}

const ZEBES_TILE_LAYOUT: SheetLayout =
    SheetLayout::new(super::explosion::SCENE_SHEET_TILES, TileFormat::Indexed4);

impl Art {
    #[must_use]
    pub fn picture(&self, picture: SpritePictureRef) -> Option<&Spritemap> {
        let mut matches = self
            .pictures
            .iter()
            .filter(|binding| binding.picture == picture);
        let PictureBinding { map: art, .. } = matches.next()?;
        if art.entries.is_empty() || matches.next().is_some() {
            None
        } else {
            Some(art)
        }
    }

    pub fn validate(&self) -> Result<(), super::InvalidContent> {
        if self.flat_map.len() != 32 * 32
            || self.ship_map.len() != super::explosion::AFFINE_DRAWING_CELLS
        {
            Err(super::InvalidContent::ZebesMap)
        } else {
            self.validate_tiles()
        }
    }

    fn validate_tiles(&self) -> Result<(), super::InvalidContent> {
        if ZEBES_TILE_LAYOUT.can_accept(&self.zebes_tiles) {
            Ok(())
        } else {
            Err(super::InvalidContent::ZebesTiles)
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
        match required.find(|placement| self.art.picture(placement.picture).is_none()) {
            Some(placed) => Err(super::InvalidContent::ZebesPicture(placed.picture)),
            None => Ok(()),
        }
    }
}
