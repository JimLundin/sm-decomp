pub mod body;
pub mod map;
pub mod palettes;

use crate::assets::art::TileSheet;
use crate::pose::PoseId;
use crate::spritemap::{SpriteAttributes, Spritemap};
use core::num::NonZeroU16;
use player::appearance::Figure;

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SpriteId(pub u16);

pub use player::appearance::{FrameTiles, TilesId};

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
pub struct TileUpload {
    pub first: TileStrip,
    pub second: Option<TileStrip>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[serde(try_from = "TileSheet")]
pub struct TileStrip(TileSheet);

impl TileStrip {
    #[must_use]
    pub fn new(tiles: TileSheet) -> Option<Self> {
        Self::try_from(tiles).ok()
    }

    #[must_use]
    pub const fn tiles(&self) -> &TileSheet {
        &self.0
    }
}

impl TryFrom<TileSheet> for TileStrip {
    type Error = &'static str;

    fn try_from(tiles: TileSheet) -> Result<Self, Self::Error> {
        const TILES_PER_STRIP: usize = 8;
        if !(1..=TILES_PER_STRIP).contains(&tiles.0.len()) {
            return Err("Samus strip tile count");
        }
        if !tiles.fits_4bpp() {
            return Err("Samus strip pixel");
        }
        Ok(Self(tiles))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize)]
pub struct Frame {
    pub top: Option<SpriteId>,
    pub bottom: Option<SpriteId>,
    pub chest: ChestLayer,
    pub origin_y: i16,
    pub tiles: Option<FrameTiles>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize)]
pub enum ChestLayer {
    Hidden,
    Shown,
}

#[derive(serde::Serialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FrameNumber(pub u16);

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct PoseArt {
    pub figure: Figure,
    pub frames: Vec<Frame>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize)]
pub struct Chest {
    pub left: u16,
    pub up: u16,
    pub attributes: SpriteAttributes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct WallJumpDustArt {
    pub looks: [SpriteAttributes; 4],
    pub visits: [NonZeroU16; 4],
}

#[derive(serde::Serialize, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct SpriteSheet {
    pub sprites: Vec<Spritemap>,
    pub uploads: Vec<TileUpload>,
}

impl SpriteSheet {
    #[must_use]
    pub fn sprite(&self, id: SpriteId) -> Option<&Spritemap> {
        self.sprites.get(usize::from(id.0))
    }

    #[must_use]
    pub fn upload(&self, id: TilesId) -> Option<&TileUpload> {
        self.uploads.get(usize::from(id.0))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Unkeyed {
    pub id: PoseId,
    pub frames: Vec<Frame>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct SamusAssets {
    pub sheet: SpriteSheet,
    pub clips: Vec<PoseArt>,
    pub unkeyed: Vec<Unkeyed>,
    pub chest: Chest,
}

impl SamusAssets {
    #[must_use]
    pub fn clip(&self, figure: Figure) -> Option<&PoseArt> {
        let shown = map::shown_figure(figure);
        self.clips.iter().find(|clip| clip.figure == shown)
    }

    #[must_use]
    pub fn unkeyed(&self, id: PoseId) -> Option<&Unkeyed> {
        self.unkeyed.iter().find(|pose| pose.id == id)
    }
}

#[cfg(test)]
mod tests;
