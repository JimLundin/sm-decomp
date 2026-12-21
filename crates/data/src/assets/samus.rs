pub mod body;
pub mod looks;
pub mod map;
pub mod palettes;

use crate::assets::art::TileSheet;
use crate::pose::PoseId;
use crate::spritemap::{SpriteAttributes, Spritemap};
use core::num::NonZeroU16;
use player::appearance::Figure;
use player::pose::Pose;
use types::{Radius, weapons::FiringDirection};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PoseContent {
    pub pose: Pose,
    pub radius: Radius,
    pub cannon_heading: Option<FiringDirection>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PoseContentFault {
    Conflicting(Pose),
    Missing(Pose),
}

impl PoseContent {
    pub fn validate(entries: &[Self]) -> Result<(), PoseContentFault> {
        let conflict = entries.iter().enumerate().find(|(index, entry)| {
            entries
                .iter()
                .take(*index)
                .any(|prior| prior.pose == entry.pose && prior != *entry)
        });
        if let Some((_, entry)) = conflict {
            return Err(PoseContentFault::Conflicting(entry.pose));
        }
        if let Some(entry) = map::MAP
            .iter()
            .find(|entry| Self::select(entries, entry.key).is_none())
        {
            return Err(PoseContentFault::Missing(entry.key));
        }
        Ok(())
    }

    #[must_use]
    pub fn select(entries: &[Self], pose: Pose) -> Option<&Self> {
        entries.iter().find(|entry| entry.pose == pose).or_else(|| {
            entries
                .iter()
                .find(|entry| entry.pose == map::shown_as(pose))
        })
    }
}

#[derive(
    serde::Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Deserialize,
)]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Frame {
    pub top: Option<SpriteId>,
    pub bottom: Option<SpriteId>,
    pub chest: ChestLayer,
    pub origin_y: i16,
    pub tiles: Option<FrameTiles>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum ChestLayer {
    Hidden,
    Shown,
}

#[derive(
    serde::Serialize,
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    serde::Deserialize,
)]
pub struct FrameNumber(pub u16);

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PoseArt {
    pub figure: Figure,
    pub frames: Vec<Frame>,
}

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct Chest {
    pub left: u16,
    pub up: u16,
    pub attributes: SpriteAttributes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct WallJumpDustArt {
    pub looks: [SpriteAttributes; 4],
    pub visits: [NonZeroU16; 4],
}

#[derive(serde::Serialize, Clone, Debug, Default, PartialEq, Eq, Hash, serde::Deserialize)]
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

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Unkeyed {
    pub id: PoseId,
    pub frames: Vec<Frame>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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
