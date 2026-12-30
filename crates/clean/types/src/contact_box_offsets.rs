use serde::{Deserialize, Serialize};

use crate::shape_fault::ShapeError;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Edges", into = "Edges")]
pub struct ContactBoxOffsets {
    left: i16,
    top: i16,
    right: i16,
    bottom: i16,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
struct Edges {
    left: i16,
    top: i16,
    right: i16,
    bottom: i16,
}

impl TryFrom<Edges> for ContactBoxOffsets {
    type Error = ShapeError;

    fn try_from(
        Edges {
            left,
            top,
            right,
            bottom,
        }: Edges,
    ) -> Result<Self, Self::Error> {
        Self::new(left, top, right, bottom).ok_or(ShapeError::UnorderedEdges)
    }
}

impl From<ContactBoxOffsets> for Edges {
    fn from(offsets: ContactBoxOffsets) -> Self {
        Self {
            left: offsets.left,
            top: offsets.top,
            right: offsets.right,
            bottom: offsets.bottom,
        }
    }
}

impl ContactBoxOffsets {
    #[must_use]
    pub const fn new(left: i16, top: i16, right: i16, bottom: i16) -> Option<Self> {
        if left <= right && top <= bottom {
            Some(Self {
                left,
                top,
                right,
                bottom,
            })
        } else {
            None
        }
    }

    #[must_use]
    pub const fn left(self) -> i16 {
        self.left
    }

    #[must_use]
    pub const fn top(self) -> i16 {
        self.top
    }

    #[must_use]
    pub const fn right(self) -> i16 {
        self.right
    }

    #[must_use]
    pub const fn bottom(self) -> i16 {
        self.bottom
    }
}

impl TryFrom<[i16; 4]> for ContactBoxOffsets {
    type Error = ShapeError;

    fn try_from([left, top, right, bottom]: [i16; 4]) -> Result<Self, Self::Error> {
        Self::new(left, top, right, bottom).ok_or(ShapeError::UnorderedEdges)
    }
}

impl From<ContactBoxOffsets> for [i16; 4] {
    fn from(offsets: ContactBoxOffsets) -> Self {
        [offsets.left, offsets.top, offsets.right, offsets.bottom]
    }
}
