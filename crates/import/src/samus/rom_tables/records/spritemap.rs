use super::PoseId;
use super::animation::AnimationFrame;
use data::spritemap::Spritemap;
use types::bounded::{Sum, add_words};

pub const LANDING_FRAMES: usize = 16;
pub const TRANSITION_FRAMES: usize = 24;
pub const DRAINED_FRAMES: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Half {
    Top,
    Bottom,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SpritemapIndex(pub u16);

impl SpritemapIndex {
    const fn at_frame(self, AnimationFrame(frame): AnimationFrame) -> Self {
        let Self(first) = self;
        let Sum {
            value: low_word,
            carry: _,
        } = add_words(first, frame);
        Self(low_word.get())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PositionOffsets {
    pub landing: [u8; LANDING_FRAMES],
    pub transition: [i8; TRANSITION_FRAMES],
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

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct PoseHalves {
    pub top: Vec<SpritemapIndex>,
    pub bottom: Vec<SpritemapIndex>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct SamusSpritemaps {
    halves: PoseHalves,
    pointers: Vec<Option<usize>>,
    maps: Vec<Spritemap>,
    pub offsets: PositionOffsets,
}

impl SamusSpritemaps {
    #[must_use]
    pub const fn new(
        halves: PoseHalves,
        pointers: Vec<Option<usize>>,
        maps: Vec<Spritemap>,
        offsets: PositionOffsets,
    ) -> Self {
        Self {
            halves,
            pointers,
            maps,
            offsets,
        }
    }

    #[must_use]
    pub fn index(&self, half: Half, pose: PoseId, frame: AnimationFrame) -> Option<SpritemapIndex> {
        let table = match half {
            Half::Top => &self.halves.top,
            Half::Bottom => &self.halves.bottom,
        };
        let PoseId(ordinal) = pose;
        let first = table.get(usize::from(ordinal))?;
        Some(first.at_frame(frame))
    }

    #[must_use]
    pub fn spritemap(&self, index: SpritemapIndex) -> Option<&Spritemap> {
        let SpritemapIndex(ordinal) = index;
        let map = self.pointers.get(usize::from(ordinal)).copied().flatten()?;
        self.maps.get(map)
    }
}
