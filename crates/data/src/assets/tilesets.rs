use crate::assets::art::{BlockLook, PaletteSet, TileSheet};
use rooms::loader::TilesetId;
use serde::{Deserialize, Serialize};
use types::keyed::Table;

pub const SHARED_BLOCKS: u16 = 0x100;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct SharedElements {
    pub looks: Vec<BlockLook>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Tileset {
    pub sheet: TileSheet,
    pub looks: Vec<BlockLook>,
    pub palettes: PaletteSet,
    pub block_source: BlockSource,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockSource {
    Own,
    SharedThenOwn,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct Tilesets {
    pub shared: SharedElements,
    pub sets: Table<TilesetId, Tileset>,
}

impl Tilesets {
    #[must_use]
    pub fn get(&self, id: TilesetId) -> Option<&Tileset> {
        self.sets.get(id)
    }

    #[must_use]
    pub fn block(&self, id: TilesetId, number: u16) -> Option<BlockLook> {
        let tileset = self.get(id)?;
        match (tileset.block_source, number.checked_sub(SHARED_BLOCKS)) {
            (BlockSource::Own, _) => tileset.looks.get(usize::from(number)),
            (BlockSource::SharedThenOwn, Some(own)) => tileset.looks.get(usize::from(own)),
            (BlockSource::SharedThenOwn, None) => self.shared.looks.get(usize::from(number)),
        }
        .copied()
    }
}

pub const BRINSTAR: TilesetId = TilesetId(0);
pub const CERES: TilesetId = TilesetId(1);
pub const CERES_ESCAPE: TilesetId = TilesetId(2);
pub const CERES_ELEVATOR: TilesetId = TilesetId(3);
pub const CERES_ELEVATOR_ESCAPE: TilesetId = TilesetId(4);
pub const CERES_RIDLEY: TilesetId = TilesetId(5);
pub const CERES_RIDLEY_ESCAPE: TilesetId = TilesetId(6);

#[cfg(test)]
mod tests;
