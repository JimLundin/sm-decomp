use core::ops::RangeInclusive;

use types::Pair;

use super::figure::{SpritePiece, SpriteSize};
use super::request::{SpriteClip, SpriteSpan};

const PLANE_COLUMNS: u16 = 512;
const PLANE_ROWS: RangeInclusive<i16> = 0..=255;
const ROWS_SHOWN: RangeInclusive<i16> = -32..=223;
const PARKED: PlaneSpot = PlaneSpot {
    column: 384,
    row: 224,
};
const SINKING_ROW: u8 = 240;
const LARGE_CARRY_FROM: u32 = 32_768;
const SMALL_CARRY_FROM: u32 = 65_536;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaneSpot {
    pub column: u16,
    pub row: u8,
}

pub fn spot(clip: SpriteClip, place: Pair<i16>, piece: &SpritePiece) -> Option<PlaneSpot> {
    let column = column(place.x, piece.offset.x());
    let dy = i16::from(piece.offset.y());
    match clip {
        SpriteClip::Wraps => Some(PlaneSpot {
            column,
            row: plane_row(place.y.wrapping_add(dy)),
        }),
        SpriteClip::LeavesOut(rows) => left_out(rows, column, place.y.wrapping_add(dy)),
        SpriteClip::Parks => Some(parks(column, place.y, dy)),
        SpriteClip::Sinks { column_carry } => {
            let carry = if column_carry {
                carry(piece.size, place.x, piece.offset.x())
            } else {
                0
            };
            Some(sinks(column, place.y, dy.wrapping_add(carry)))
        }
    }
}

const fn column(x: i16, dx: i16) -> u16 {
    x.cast_unsigned().wrapping_add(dx.cast_unsigned()) % PLANE_COLUMNS
}

const fn plane_row(y: i16) -> u8 {
    let [low, _] = y.to_le_bytes();
    low
}

fn row_in_block(y: i16) -> i16 {
    i16::from(plane_row(y))
}

fn left_out(rows: SpriteSpan, column: u16, y: i16) -> Option<PlaneSpot> {
    if rows.holds(y) {
        Some(PlaneSpot {
            column,
            row: plane_row(y),
        })
    } else {
        None
    }
}

fn parks(column: u16, y: i16, dy: i16) -> PlaneSpot {
    let (row, accepted) = if PLANE_ROWS.contains(&y) {
        let row = y.wrapping_add(dy);
        (row, ROWS_SHOWN.contains(&row))
    } else {
        let row = row_in_block(y).wrapping_add(dy);
        (row, !ROWS_SHOWN.contains(&row))
    };
    if accepted {
        PlaneSpot {
            column,
            row: plane_row(row),
        }
    } else {
        PARKED
    }
}

fn sinks(column: u16, y: i16, dy_and_carry: i16) -> PlaneSpot {
    let (row, accepted) = if PLANE_ROWS.contains(&y) {
        let row = y.wrapping_add(dy_and_carry);
        (row, PLANE_ROWS.contains(&row))
    } else {
        let row = row_in_block(y).wrapping_add(dy_and_carry);
        (row, !PLANE_ROWS.contains(&row))
    };
    let row = if accepted {
        plane_row(row)
    } else {
        SINKING_ROW
    };
    PlaneSpot { column, row }
}

const fn carry_from(size: SpriteSize) -> u32 {
    match size {
        SpriteSize::Large => LARGE_CARRY_FROM,
        SpriteSize::Small => SMALL_CARRY_FROM,
    }
}

fn carry(size: SpriteSize, x: i16, dx: i16) -> i16 {
    let reach =
        u32::from(x.cast_unsigned()).strict_add(u32::from(dx.cast_unsigned() % PLANE_COLUMNS));
    i16::from(reach >= carry_from(size))
}
