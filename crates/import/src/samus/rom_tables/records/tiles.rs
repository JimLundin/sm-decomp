use super::PoseId;
use super::animation::AnimationFrame;
use crate::reader::Why;
use data::assets::samus::TilesId;
use data::dma::GraphicsRef;
use serde::{Deserialize, Serialize};

#[derive(
    Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash,
)]
pub struct TileDefinitionId(pub u16);

impl TileDefinitionId {
    #[must_use]
    pub const fn index(self) -> usize {
        types::bounded::word_index(self.0)
    }

    #[must_use]
    pub const fn tiles(self) -> TilesId {
        TilesId(self.0)
    }
}

pub(in super::super) fn definition_at_pointer(
    pointers: &[u16],
    pointer: u16,
) -> Result<TileDefinitionId, Why> {
    let index = pointers.binary_search(&pointer).map_err(|_| Why::Layout)?;
    u16::try_from(index)
        .map(TileDefinitionId)
        .map_err(|_| Why::Range)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TileDefinition {
    pub source: GraphicsRef,
    pub first: u16,
    pub second: u16,
}

impl TileDefinition {
    #[must_use]
    pub const fn second_source(&self) -> GraphicsRef {
        GraphicsRef {
            bank: self.source.bank,
            offset: self.source.offset.wrapping_add(self.first),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct FrameTiles {
    pub top: TileDefinitionId,
    pub bottom: Option<TileDefinitionId>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct SamusTiles {
    frames: Vec<Vec<FrameTiles>>,
    pointers: Vec<u16>,
    definitions: Vec<TileDefinition>,
}

impl SamusTiles {
    #[must_use]
    pub const fn with_pointers(
        frames: Vec<Vec<FrameTiles>>,
        pointers: Vec<u16>,
        definitions: Vec<TileDefinition>,
    ) -> Self {
        Self {
            frames,
            pointers,
            definitions,
        }
    }

    #[must_use]
    pub fn new(frames: Vec<Vec<FrameTiles>>, definitions: Vec<TileDefinition>) -> Option<Self> {
        let pointers = (0..definitions.len())
            .map(|index| u16::try_from(index.checked_mul(7)?).ok())
            .collect::<Option<Vec<u16>>>()?;
        Some(Self::with_pointers(frames, pointers, definitions))
    }

    #[must_use]
    pub fn frame(&self, pose: PoseId, frame: AnimationFrame) -> Option<FrameTiles> {
        self.frames.get(pose.index())?.get(frame.index()).copied()
    }

    #[must_use]
    pub fn definition(&self, id: TileDefinitionId) -> Option<&TileDefinition> {
        self.definitions.get(id.index())
    }

    #[must_use]
    pub fn at_pointer(&self, pointer: u16) -> Option<TileDefinitionId> {
        definition_at_pointer(&self.pointers, pointer).ok()
    }

    #[must_use]
    pub fn pointer(&self, id: TileDefinitionId) -> Option<u16> {
        self.pointers.get(id.index()).copied()
    }

    pub(crate) fn into_pointers(self) -> Vec<u16> {
        self.pointers
    }

    pub(crate) fn definitions(&self) -> &[TileDefinition] {
        &self.definitions
    }

    #[must_use]
    pub const fn definition_count(&self) -> usize {
        self.definitions.len()
    }
}
