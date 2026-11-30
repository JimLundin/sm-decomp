//! Spritemaps for each half of Samus's body and the offsets that place them.

use super::PoseId;
use super::animation::AnimationFrame;
use crate::spritemap::Spritemap;

/// Landing offsets: poses 0xA4 to 0xA7, four frames each.
pub const LANDING_FRAMES: usize = 16;
/// Transition offsets: poses 0x35 to 0x40, two frames each.
pub const TRANSITION_FRAMES: usize = 24;
/// Drained offsets: one per frame.
pub const DRAINED_FRAMES: usize = 32;

/// A half of Samus's body, each drawn from its own spritemap.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Half {
    /// The top half, drawn first.
    Top,
    /// The bottom half.
    Bottom,
}

/// An index into the spritemap pointer table: a half's first index for her pose plus her
/// animation frame. The original keeps it as a plain word, so it goes out unchanged.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SpritemapIndex(pub u16);

/// The offsets that move a spritemap's origin up or down from her position for some poses.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PositionOffsets {
    /// Landing, subtracted: `(pose - 0xA4) * 4 + frame`. The original reads a word and keeps
    /// only its low byte's effect on OAM, so the byte is kept.
    pub landing: [u8; LANDING_FRAMES],
    /// The transitions, added: `(pose - 0x35) * 2 + frame`.
    pub transition: [i8; TRANSITION_FRAMES],
    /// Drained by a metroid, added, by frame.
    pub drained: [i8; DRAINED_FRAMES],
}

impl Default for PositionOffsets {
    fn default() -> Self {
        Self {
            landing: [0; LANDING_FRAMES],
            transition: [0; TRANSITION_FRAMES],
            drained: [0; DRAINED_FRAMES],
        }
    }
}

/// Samus's spritemaps and the tables that select them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct SamusSpritemaps {
    top: Vec<SpritemapIndex>,
    bottom: Vec<SpritemapIndex>,
    /// By spritemap index: which of `maps` it points at, `None` for a zero pointer.
    pointers: Vec<Option<usize>>,
    maps: Vec<Spritemap>,
    /// The position offsets.
    pub offsets: PositionOffsets,
}

impl SamusSpritemaps {
    /// The halves' first indices, a map index for each pointer slot and the decoded maps.
    #[must_use]
    pub const fn new(
        top: Vec<SpritemapIndex>,
        bottom: Vec<SpritemapIndex>,
        pointers: Vec<Option<usize>>,
        maps: Vec<Spritemap>,
        offsets: PositionOffsets,
    ) -> Self {
        Self {
            top,
            bottom,
            pointers,
            maps,
            offsets,
        }
    }

    /// The spritemap index of `half` for `pose` at `frame`, or `None` past the pose table.
    #[must_use]
    pub fn index(&self, half: Half, pose: PoseId, frame: AnimationFrame) -> Option<SpritemapIndex> {
        let table = match half {
            Half::Top => &self.top,
            Half::Bottom => &self.bottom,
        };
        let first = table.get(usize::from(pose.0))?;
        Some(SpritemapIndex(first.0.wrapping_add(frame.0)))
    }

    /// The spritemap `index` draws, or `None` for a zero pointer or an index past the table.
    ///
    /// The original reads a zero pointer's count from low work RAM, and an
    /// index past the table from the spritemaps after it; here neither draws
    /// (docs/LEGACY.md).
    #[must_use]
    pub fn spritemap(&self, index: SpritemapIndex) -> Option<&Spritemap> {
        let map = self.pointers.get(usize::from(index.0)).copied().flatten()?;
        self.maps.get(map)
    }
}
