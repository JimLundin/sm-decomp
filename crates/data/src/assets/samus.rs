pub mod body;
pub mod map;
pub mod palettes;

use crate::dma::BusAddress;
use crate::pose::PoseId;
use crate::spritemap::{SpriteAttributes, Spritemap};
use core::num::NonZeroU16;
use player::appearance::Figure;

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SpriteId(pub u16);

pub use player::appearance::{FrameTiles, TilesId};

#[derive(serde::Serialize, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct TileUpload {
    pub source: BusAddress,
    pub first: Vec<u8>,
    pub second: Vec<u8>,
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
