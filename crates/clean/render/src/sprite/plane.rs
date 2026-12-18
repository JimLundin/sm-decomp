use core::ops::RangeInclusive;

use serde::{Deserialize, Serialize};
use types::Pair;

use super::figure::SpritePiece;
use super::look::SpriteSize;
use super::request::{SpriteClip, SpriteSpan};

const PLANE_COLUMNS: u16 = 512;
const PLANE_ROWS: RangeInclusive<i16> = 0..=255;
const PLANE_ROW_COUNT: i16 = 256;
const ROWS_SHOWN: RangeInclusive<i16> = -32..=223;
const FIRST_ROW_ABOVE: u8 = 224;
const PARKED: PlaneSpot = PlaneSpot {
    column: 384,
    row: 224,
    decoded: SpriteDecodedPlace::Parked,
};
const SINKING_ROW: u8 = 240;
const LARGE_CARRY_FROM: u32 = 32_768;
const SMALL_CARRY_FROM: u32 = 65_536;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpriteDecodedPlace {
    Point(Pair<i16>),
    Parked,
    Sunk,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaneSpot {
    pub column: u16,
    pub row: u8,
    pub decoded: SpriteDecodedPlace,
}

impl PlaneSpot {
    fn ordinary(column: u16, row: u8) -> Self {
        let y = if row < FIRST_ROW_ABOVE {
            i16::from(row)
        } else {
            i16::from(row).strict_sub(PLANE_ROW_COUNT)
        };
        Self {
            column,
            row,
            decoded: SpriteDecodedPlace::Point(Pair {
                x: column.cast_signed(),
                y,
            }),
        }
    }
}

pub fn spot(clip: SpriteClip, place: Pair<i16>, piece: &SpritePiece) -> Option<PlaneSpot> {
    let column = column(place.x, piece.offset.x());
    let dy = i16::from(piece.offset.y());
    match clip {
        SpriteClip::Wraps => Some(PlaneSpot::ordinary(
            column,
            plane_row(place.y.wrapping_add(dy)),
        )),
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

fn left_out(rows: SpriteSpan, column: u16, y: i16) -> Option<PlaneSpot> {
    if rows.holds(y) {
        Some(PlaneSpot::ordinary(column, plane_row(y)))
    } else {
        None
    }
}

fn projected_row(y: i16, dy: i16, visible: &RangeInclusive<i16>) -> Option<u8> {
    let on_plane = PLANE_ROWS.contains(&y);
    let from = if on_plane { y } else { i16::from(plane_row(y)) };
    let row = from.wrapping_add(dy);
    if visible.contains(&row) == on_plane {
        Some(plane_row(row))
    } else {
        None
    }
}

fn parks(column: u16, y: i16, dy: i16) -> PlaneSpot {
    let Some(row) = projected_row(y, dy, &ROWS_SHOWN) else {
        return PARKED;
    };
    PlaneSpot::ordinary(column, row)
}

fn sinks(column: u16, y: i16, dy_and_carry: i16) -> PlaneSpot {
    let Some(row) = projected_row(y, dy_and_carry, &PLANE_ROWS) else {
        return PlaneSpot {
            column,
            row: SINKING_ROW,
            decoded: SpriteDecodedPlace::Sunk,
        };
    };
    PlaneSpot::ordinary(column, row)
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
