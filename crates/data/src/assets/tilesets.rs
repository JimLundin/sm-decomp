use crate::assets::art::{BlockLook, PaletteSet, TileSheet};
use crate::assets::registry::define_registry;
use rooms::loader::TilesetId;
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
pub enum BlockSource {
    #[default]
    Own,
    SharedThenOwn,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct Tilesets {
    pub shared: SharedElements,
    pub sets: Vec<Tileset>,
}

impl Tilesets {
    pub(super) fn validate_registry(&self) -> Result<(), TilesetId> {
        for id in TILESETS.ids() {
            let _ = self.get(id).filter(|row| row.id == id).ok_or(id)?;
        }
        match self.sets.get(TILESETS.names().len()) {
            Some(row) => Err(row.id),
            None => Ok(()),
        }
    }

    #[must_use]
    pub fn get(&self, TilesetId(id): TilesetId) -> Option<&Tileset> {
        self.sets.get(usize::from(id))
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
    TILESETS.name_of(id)
}

#[cfg(test)]
mod tests;
