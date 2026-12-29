pub mod body;
pub mod looks;
pub mod map;
pub mod palettes;

use crate::assets::art::TileSheet;
use crate::pose::PoseId;
use crate::spritemap::{SpriteAttributes, Spritemap};
use core::num::NonZeroU16;
use enum_map::EnumMap;
use player::appearance::{DustClip, DustLook, Figure};
use player::pose::Pose;
use std::collections::HashMap;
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
struct PoseIndex {
    by_pose: HashMap<Pose, PoseOccurrences>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct PoseOccurrences {
    first: usize,
    count: usize,
}

impl PoseOccurrences {
    fn observe(
        &mut self,
        entries: &[PoseContent],
        entry: &PoseContent,
        limit: usize,
    ) -> Result<(), PoseContentFault> {
        if entries.get(self.first) != Some(entry) || self.count >= limit {
            Err(PoseContentFault::Conflicting(entry.pose))
        } else {
            self.count = self.count.strict_add(1);
            Ok(())
        }
    }
}

impl PoseContent {
    pub fn validate(entries: &[Self]) -> Result<(), PoseContentFault> {
        PoseIndex::new(entries)?.require_cartridge_poses()
    }
}

impl PoseIndex {
    fn new(entries: &[PoseContent]) -> Result<Self, PoseContentFault> {
        let mut index = Self {
            by_pose: HashMap::with_capacity(entries.len()),
        };
        let sprites = map::sprite_counts();
        for (position, entry) in entries.iter().enumerate() {
            let limit = sprites.get(&entry.pose).copied().unwrap_or(1);
            let previous = index.by_pose.entry(entry.pose).or_insert(PoseOccurrences {
                first: position,
                count: 0,
            });
            previous.observe(entries, entry, limit)?;
        }
        Ok(index)
    }

    fn require_cartridge_poses(&self) -> Result<(), PoseContentFault> {
        match map::MAP
            .iter()
            .find(|entry| self.position(entry.key).is_none())
        {
            Some(entry) => Err(PoseContentFault::Missing(entry.key)),
            None => Ok(()),
        }
    }

    fn position(&self, pose: Pose) -> Option<usize> {
        self.by_pose
            .get(&pose)
            .or_else(|| self.by_pose.get(&map::shown_as(pose)))
            .map(|entry| entry.first)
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

impl SpriteId {
    #[must_use]
    pub fn index(self) -> usize {
        usize::from(self.0)
    }
}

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
    type Error = super::RowFault;

    fn try_from(tiles: TileSheet) -> Result<Self, Self::Error> {
        const TILES_PER_STRIP: usize = 8;
        if !(1..=TILES_PER_STRIP).contains(&tiles.as_slice().len()) {
            return Err(super::RowFault::StripTileCount);
        }
        if tiles.is_4bpp() {
            Ok(Self(tiles))
        } else {
            Err(super::RowFault::StripPixel)
        }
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
pub struct JumpDustArt {
    pub looks: [SpriteAttributes; 4],
    pub visits: [NonZeroU16; 4],
}

impl JumpDustArt {
    #[must_use]
    pub fn clip(&self) -> DustClip {
        DustClip(EnumMap::from_fn(|look| self.visit(look)))
    }

    const fn visit(&self, look: DustLook) -> NonZeroU16 {
        let &visit = dust_art_row(&self.visits, look);
        visit
    }

    #[must_use]
    pub const fn attributes(&self, look: DustLook) -> SpriteAttributes {
        let &attributes = dust_art_row(&self.looks, look);
        attributes
    }
}

const fn dust_art_row<T>(rows: &[T; 4], look: DustLook) -> &T {
    let [first, second, third, fourth] = rows;
    match look {
        DustLook::First => first,
        DustLook::Second => second,
        DustLook::Third => third,
        DustLook::Fourth => fourth,
    }
}

#[derive(serde::Serialize, Clone, Debug, Default, PartialEq, Eq, Hash, serde::Deserialize)]
pub struct SpriteSheet {
    pub sprites: Vec<Spritemap>,
    pub uploads: Vec<TileUpload>,
}

impl SpriteSheet {
    #[must_use]
    pub fn sprite(&self, id: SpriteId) -> Option<&Spritemap> {
        self.sprites.get(id.index())
    }

    #[must_use]
    pub fn upload(&self, id: TilesId) -> Option<&TileUpload> {
        self.uploads.get(id.index())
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

const fn art_figure(art: &PoseArt) -> Figure {
    art.figure
}

const fn unkeyed_id(pose: &Unkeyed) -> PoseId {
    pose.id
}

impl TryFrom<SamusAssetRows> for SamusAssets {
    type Error = super::RowFault;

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
    ) -> Result<Self, super::RowFault> {
        let by_figure =
            super::positions(&clips, art_figure).map_err(|_| super::RowFault::DuplicatePoseArt)?;
        let by_id = super::positions(&unkeyed, unkeyed_id)
            .map_err(|_| super::RowFault::DuplicateUnkeyedPose)?;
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
        self.clips.get(self.by_figure.get(&shown).copied()?)
    }

    #[must_use]
    pub fn unkeyed(&self, id: PoseId) -> Option<&Unkeyed> {
        self.unkeyed.get(self.by_id.get(&id).copied()?)
    }
}

#[cfg(test)]
mod tests;
