//! Samus's tile uploads and the graphics they reference.

use super::PoseId;
use super::animation::AnimationFrame;
use data::dma::GraphicsRef;
use serde::{Deserialize, Serialize};

/// A tiles definition, by its place among the ones the animation definitions name, in ROM
/// order.
#[derive(
    Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash,
)]
pub struct TileDefinitionId(pub u16);

/// One half's tile upload: two DMAs from consecutive graphics.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TileDefinition {
    /// Part 1's graphics.
    pub source: GraphicsRef,
    /// Part 1's size in bytes; 0 is the DMA's 10000h.
    pub first: u16,
    /// Part 2's size in bytes; 0 transfers nothing.
    pub second: u16,
}

impl TileDefinition {
    /// Part 2's graphics: on from part 1's by its size, within the bank as the DMA's
    /// address register wraps.
    #[must_use]
    pub const fn second_source(&self) -> GraphicsRef {
        GraphicsRef {
            offset: self.source.offset.wrapping_add(self.first),
            ..self.source
        }
    }
}

/// The tiles definitions one animation frame uploads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct FrameTiles {
    /// The top half's.
    pub top: TileDefinitionId,
    /// The bottom half's, if the frame has one.
    pub bottom: Option<TileDefinitionId>,
}

/// Samus's tiles definitions and which each pose's frames upload.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct SamusTiles {
    /// By pose, by animation frame.
    frames: Vec<Vec<FrameTiles>>,
    /// By id: where the original keeps the definition, the word it stores in work RAM.
    pointers: Vec<u16>,
    /// By id.
    definitions: Vec<TileDefinition>,
}

impl SamusTiles {
    /// Upload tables with their original definition pointers, ordered by definition id.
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

    /// The tables from parts, for tests: each pose's frames and the definitions by id,
    /// definition `n` kept at pointer `n * 7`.
    #[must_use]
    pub fn new(frames: Vec<Vec<FrameTiles>>, definitions: Vec<TileDefinition>) -> Self {
        let pointers = (0..definitions.len())
            .map(|index| u16::try_from(index.wrapping_mul(7)).unwrap_or(u16::MAX))
            .collect();
        Self::with_pointers(frames, pointers, definitions)
    }

    /// What `pose` uploads at `frame`, or `None` past its frames.
    #[must_use]
    pub fn frame(&self, pose: PoseId, frame: AnimationFrame) -> Option<FrameTiles> {
        self.frames
            .get(usize::from(pose.0))?
            .get(usize::from(frame.0))
            .copied()
    }

    /// The definition `id` names.
    #[must_use]
    pub fn definition(&self, id: TileDefinitionId) -> Option<&TileDefinition> {
        self.definitions.get(usize::from(id.0))
    }

    /// The definition the original keeps at the 16-bit `pointer`.
    #[must_use]
    pub fn at_pointer(&self, pointer: u16) -> Option<TileDefinitionId> {
        let index = self.pointers.binary_search(&pointer).ok()?;
        u16::try_from(index).ok().map(TileDefinitionId)
    }

    /// The 16-bit pointer the original keeps for `id`.
    #[must_use]
    pub fn pointer(&self, id: TileDefinitionId) -> Option<u16> {
        self.pointers.get(usize::from(id.0)).copied()
    }

    /// The definitions in their original ID order, which keeps queued IDs stable.
    pub(crate) fn definitions(&self) -> &[TileDefinition] {
        &self.definitions
    }

    /// How many definitions the frames name.
    #[must_use]
    pub const fn definition_count(&self) -> usize {
        self.definitions.len()
    }
}
