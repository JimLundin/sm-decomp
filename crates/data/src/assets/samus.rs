pub mod body;
pub mod key;
pub mod map;
pub mod motion;
pub mod palettes;

use crate::dma::BusAddress;
use crate::pose::PoseId;
use crate::spritemap::{SpriteAttributes, Spritemap};
use core::num::NonZeroU16;
use key::{Dress, Pose, Worn, shown_as};
use serde::{Deserialize, Serialize};

#[derive(
    serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash,
)]
pub struct SpriteId(pub u16);

#[derive(
    Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash,
)]
pub struct TilesId(pub u16);

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct TileUpload {
    pub first: Vec<u8>,
    pub second: Vec<u8>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FrameTiles {
    pub top: TilesId,
    pub bottom: Option<TilesId>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Frame {
    pub top: Option<SpriteId>,
    pub bottom: Option<SpriteId>,
    pub chest: bool,
    pub origin_y: i16,
    pub tiles: Option<FrameTiles>,
}

#[derive(
    serde::Serialize,
    serde::Deserialize,
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
)]
pub struct FrameNumber(pub u16);

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct PoseArt<Shown = Frame> {
    pub key: Pose,
    pub worn: Worn,
    pub frames: Vec<Shown>,
}

#[derive(
    serde::Serialize, serde::Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash,
)]
pub struct Chest {
    pub left: u16,
    pub up: u16,
    pub attributes: SpriteAttributes,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct WallJumpDustArt {
    pub looks: [SpriteAttributes; 4],
    pub visits: [NonZeroU16; 4],
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq, Eq, Hash)]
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

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Unkeyed {
    pub id: PoseId,
    pub frames: Vec<Frame>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct SamusAssets<Shown = Frame> {
    pub sheet: SpriteSheet,
    pub clips: Vec<PoseArt<Shown>>,
    pub unkeyed: Vec<Unkeyed>,
    pub upload_sources: Vec<BusAddress>,
    pub chest: Chest,
}

impl<Shown> SamusAssets<Shown> {
    #[must_use]
    pub fn clip(&self, key: Pose, dress: Dress) -> Option<&PoseArt<Shown>> {
        self.clips.get(self.clip_index(key, dress)?)
    }

    #[must_use]
    pub fn clip_index(&self, key: Pose, dress: Dress) -> Option<usize> {
        let shown = shown_as(key);
        self.clips
            .iter()
            .position(|clip| clip.key == shown && clip.worn.holds(dress))
    }

    #[must_use]
    pub fn unkeyed(&self, id: PoseId) -> Option<&Unkeyed> {
        self.unkeyed.iter().find(|pose| pose.id == id)
    }
}

#[cfg(test)]
mod tests;
