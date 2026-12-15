use crate::assets::art::{BlockLook, PaletteSet, TileSheet};
use crate::assets::registry::define_registry;
use crate::id::TilesetId;
use serde::{Deserialize, Serialize};

pub const SHARED_BLOCKS: u16 = 0x100;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct SharedElements {
    pub looks: Vec<BlockLook>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct Tileset {
    pub id: TilesetId,
    pub sheet: TileSheet,
    pub looks: Vec<BlockLook>,
    pub palettes: PaletteSet,
    #[serde(rename = "uses_shared")]
    pub block_source: BlockSource,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(from = "bool", into = "bool")]
pub enum BlockSource {
    #[default]
    Own,
    SharedThenOwn,
}

impl From<bool> for BlockSource {
    fn from(shared: bool) -> Self {
        if shared {
            Self::SharedThenOwn
        } else {
            Self::Own
        }
    }
}

impl From<BlockSource> for bool {
    fn from(source: BlockSource) -> Self {
        source == BlockSource::SharedThenOwn
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct Tilesets {
    pub shared: SharedElements,
    pub sets: Vec<Tileset>,
}

impl Tilesets {
    #[must_use]
    pub fn get(&self, id: TilesetId) -> Option<&Tileset> {
        self.sets.get(usize::from(id.0))
    }

    #[must_use]
    pub fn block(&self, id: TilesetId, number: u16) -> Option<BlockLook> {
        let tileset = self.get(id)?;
        let (looks, index) = match number.checked_sub(SHARED_BLOCKS) {
            _ if tileset.block_source == BlockSource::Own => (&tileset.looks, number),
            Some(own) => (&tileset.looks, own),
            None => (&self.shared.looks, number),
        };
        looks.get(usize::from(index)).copied()
    }
}

define_registry! {
    TILESETS: TilesetId {
        BRINSTAR = 0 => "Brinstar",
        CERES = 1 => "Ceres",
        CERES_ESCAPE = 2 => "Ceres, escape",
        CERES_ELEVATOR = 3 => "Ceres elevator",
        CERES_ELEVATOR_ESCAPE = 4 => "Ceres elevator, escape",
        CERES_RIDLEY = 5 => "Ceres Ridley",
        CERES_RIDLEY_ESCAPE = 6 => "Ceres Ridley, escape",
    }
}

#[must_use]
pub fn name(id: TilesetId) -> Option<&'static str> {
    TILESETS.name(id.0)
}

#[cfg(test)]
mod tests;
