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
use std::collections::{HashMap, hash_map::Entry};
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

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MovementPoses {
    entries: Vec<PoseContent>,
    index: PoseIndex,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct PoseIndex(HashMap<Pose, (usize, usize)>);

impl PoseContent {
    pub fn validate(entries: &[Self]) -> Result<(), PoseContentFault> {
        PoseIndex::new(entries)?.require_cartridge_poses()
    }
}

impl PoseIndex {
    fn new(entries: &[PoseContent]) -> Result<Self, PoseContentFault> {
        let mut index = HashMap::<Pose, (usize, usize)>::with_capacity(entries.len());
        for (position, entry) in entries.iter().enumerate() {
            match index.entry(entry.pose) {
                Entry::Occupied(mut previous) => {
                    let (first, count) = previous.get_mut();
                    if entries.get(*first) != Some(entry) || *count >= map::sprite_count(entry.pose)
                    {
                        return Err(PoseContentFault::Conflicting(entry.pose));
                    }
                    *count = count.wrapping_add(1);
                }
                Entry::Vacant(slot) => {
                    slot.insert((position, 1));
                }
            }
        }
        Ok(Self(index))
    }

    fn require_cartridge_poses(&self) -> Result<(), PoseContentFault> {
        if let Some(entry) = map::MAP
            .iter()
            .find(|entry| self.position(entry.key).is_none())
        {
            return Err(PoseContentFault::Missing(entry.key));
        }
        Ok(())
    }

    fn position(&self, pose: Pose) -> Option<usize> {
        self.0
            .get(&pose)
            .or_else(|| self.0.get(&map::shown_as(pose)))
            .map(|&(position, _)| position)
    }
}

impl MovementPoses {
    pub fn new(entries: Vec<PoseContent>) -> Result<Self, PoseContentFault> {
        let index = PoseIndex::new(&entries)?;
        Ok(Self { entries, index })
    }

    pub fn require_cartridge_poses(&self) -> Result<(), PoseContentFault> {
        self.index.require_cartridge_poses()
    }

    #[must_use]
    pub fn get(&self, pose: Pose) -> Option<&PoseContent> {
        self.entries.get(self.index.position(pose)?)
    }
}

impl serde::Serialize for MovementPoses {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.entries.serialize(serializer)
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
#[serde(try_from = "SamusAssetRows")]
pub struct SamusAssets {
    pub sheet: SpriteSheet,
    clips: Vec<PoseArt>,
    unkeyed: Vec<Unkeyed>,
    pub chest: Chest,
    #[serde(skip)]
    by_figure: HashMap<Figure, usize>,
    #[serde(skip)]
    by_id: HashMap<PoseId, usize>,
}

#[derive(serde::Deserialize)]
struct SamusAssetRows {
    sheet: SpriteSheet,
    clips: Vec<PoseArt>,
    unkeyed: Vec<Unkeyed>,
    chest: Chest,
}

impl TryFrom<SamusAssetRows> for SamusAssets {
    type Error = &'static str;

    fn try_from(rows: SamusAssetRows) -> Result<Self, Self::Error> {
        Self::new(rows.sheet, rows.clips, rows.unkeyed, rows.chest)
    }
}

impl SamusAssets {
    pub fn new(
        sheet: SpriteSheet,
        clips: Vec<PoseArt>,
        unkeyed: Vec<Unkeyed>,
        chest: Chest,
    ) -> Result<Self, &'static str> {
        let mut by_figure = HashMap::with_capacity(clips.len());
        for (index, clip) in clips.iter().enumerate() {
            if by_figure.insert(clip.figure, index).is_some() {
                return Err("duplicate Samus pose art");
            }
        }
        let mut by_id = HashMap::with_capacity(unkeyed.len());
        for (index, pose) in unkeyed.iter().enumerate() {
            if by_id.insert(pose.id, index).is_some() {
                return Err("duplicate unkeyed Samus pose");
            }
        }
        Ok(Self {
            sheet,
            clips,
            unkeyed,
            chest,
            by_figure,
            by_id,
        })
    }

    #[must_use]
    pub fn clips(&self) -> &[PoseArt] {
        &self.clips
    }

    #[must_use]
    pub fn clip(&self, figure: Figure) -> Option<&PoseArt> {
        let shown = map::shown_figure(figure);
        self.clips.get(*self.by_figure.get(&shown)?)
    }

    #[must_use]
    pub fn unkeyed(&self, id: PoseId) -> Option<&Unkeyed> {
        self.unkeyed.get(*self.by_id.get(&id)?)
    }
}

#[cfg(test)]
mod tests;
