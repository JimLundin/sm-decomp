use crate::assets::art::{BlockLook, PaletteSet, TileSheet};
use crate::assets::registry::{Names, Registered, Registry};
use rooms::loader::TilesetId;
use serde::{Deserialize, Serialize};

pub const SHARED_BLOCKS: u16 = 0x100;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct SharedElements {
    pub looks: Vec<BlockLook>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Tileset {
    pub id: TilesetId,
    pub sheet: TileSheet,
    pub looks: Vec<BlockLook>,
    pub palettes: PaletteSet,
    #[serde(rename = "uses_shared")]
    pub block_source: BlockSource,
}

impl Default for Tileset {
    fn default() -> Self {
        Self {
            id: TilesetId::default(),
            sheet: TileSheet::default(),
            looks: Vec::new(),
            palettes: PaletteSet::default(),
            block_source: BlockSource::Own,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockSource {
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
        match self.sets.get(TILESETS.count()) {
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

pub const BRINSTAR: TilesetId = TilesetId(0);
pub const CERES: TilesetId = TilesetId(1);
pub const CERES_ESCAPE: TilesetId = TilesetId(2);
pub const CERES_ELEVATOR: TilesetId = TilesetId(3);
pub const CERES_ELEVATOR_ESCAPE: TilesetId = TilesetId(4);
pub const CERES_RIDLEY: TilesetId = TilesetId(5);
pub const CERES_RIDLEY_ESCAPE: TilesetId = TilesetId(6);

pub const TILESETS: Registry<TilesetId> = {
    let registry = Registry::new(&[
        Registered {
            key: BRINSTAR,
            name: "Brinstar",
        },
        Registered {
            key: CERES,
            name: "Ceres",
        },
        Registered {
            key: CERES_ESCAPE,
            name: "Ceres, escape",
        },
        Registered {
            key: CERES_ELEVATOR,
            name: "Ceres elevator",
        },
        Registered {
            key: CERES_ELEVATOR_ESCAPE,
            name: "Ceres elevator, escape",
        },
        Registered {
            key: CERES_RIDLEY,
            name: "Ceres Ridley",
        },
        Registered {
            key: CERES_RIDLEY_ESCAPE,
            name: "Ceres Ridley, escape",
        },
    ]);
    assert!(
        matches!(registry.names(), Names::Unique),
        "duplicate registry name"
    );
    registry
};

#[cfg(test)]
mod tests;
