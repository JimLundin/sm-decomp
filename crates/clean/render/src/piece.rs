use serde::{Deserialize, Serialize};

use crate::rejected::RenderContentError;

pub(crate) const PLANE_COLUMNS: u16 = 512;
const HALF_PLANE_COLUMNS: i16 = 0_i16.midpoint(PLANE_COLUMNS.cast_signed());
const LEAST_PIECE_X: i16 = -HALF_PLANE_COLUMNS;
const GREATEST_PIECE_X: i16 = HALF_PLANE_COLUMNS.strict_sub(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "OffsetFields")]
pub struct PieceOffset {
    x: i16,
    y: i8,
}

impl PieceOffset {
    #[must_use]
    pub const fn from_plane(x: i16, y: i16) -> Self {
        let column = (x.cast_unsigned() % PLANE_COLUMNS).cast_signed();
        let x_on_plane = if column < HALF_PLANE_COLUMNS {
            column
        } else {
            column.strict_sub(PLANE_COLUMNS.cast_signed())
        };
        let [row, _] = y.to_le_bytes();
        Self {
            x: x_on_plane,
            y: row.cast_signed(),
        }
    }

    #[must_use]
    pub const fn new(x: i16, y: i8) -> Option<Self> {
        if LEAST_PIECE_X <= x && x <= GREATEST_PIECE_X {
            Some(Self { x, y })
        } else {
            None
        }
    }

    #[must_use]
    pub const fn x(self) -> i16 {
        self.x
    }

    #[must_use]
    pub const fn y(self) -> i8 {
        self.y
    }
}

#[derive(Deserialize)]
#[serde(rename = "PieceOffset")]
struct OffsetFields {
    x: i16,
    y: i8,
}

impl TryFrom<OffsetFields> for PieceOffset {
    type Error = RenderContentError;

    fn try_from(OffsetFields { x, y }: OffsetFields) -> Result<Self, Self::Error> {
        Self::new(x, y).ok_or(RenderContentError::PieceOffPlane)
    }
}
