use core::ops::RangeInclusive;

use serde::{Deserialize, Serialize};
use types::Pair;
use types::bounded::add_words;

use crate::piece::PLANE_COLUMNS;

use super::figure::SpritePiece;
use super::look::SpriteSize;
use super::request::{SpriteClip, SpriteSpan};

const PLANE_ROWS: RangeInclusive<i16> = 0..=255;
const PLANE_ROW_COUNT: i16 = 256;
const ROWS_SHOWN: RangeInclusive<i16> = -32..=223;
const FIRST_ROW_ABOVE: u8 = 224;
const PARKING_POSITION: PlanePosition = PlanePosition {
    column: 384,
    row: 224,
};
const SINKING_ROW: u8 = 240;
const LARGE_CARRY_FROM: u32 = 32_768;
const SMALL_CARRY_FROM: u32 = 65_536;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpriteDecodedPlace {
    Point(Pair<i16>),
    Parked,
    Sunk { column: u16 },
}

impl SpriteDecodedPlace {
    #[must_use]
    pub const fn encoded_position(self) -> PlanePosition {
        match self {
            Self::Point(point) => PlanePosition {
                column: point.x.cast_unsigned(),
                row: plane_row(point.y),
            },
            Self::Parked => PARKING_POSITION,
            Self::Sunk { column } => PlanePosition {
                column,
                row: SINKING_ROW,
            },
        }
    }

    #[must_use]
    pub const fn point(self) -> Option<Pair<i16>> {
        match self {
            Self::Point(point) => Some(point),
            Self::Parked | Self::Sunk { .. } => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlanePosition {
    pub column: u16,
    pub row: u8,
}

impl PlanePosition {
    fn decoded(self) -> SpriteDecodedPlace {
        let y = if self.row < FIRST_ROW_ABOVE {
            i16::from(self.row)
        } else {
            i16::from(self.row).strict_sub(PLANE_ROW_COUNT)
        };
        SpriteDecodedPlace::Point(Pair {
            x: self.column.cast_signed(),
            y,
        })
    }
}

pub(super) fn spot(
    clip: SpriteClip,
    place: Pair<i16>,
    piece: &SpritePiece,
) -> Option<SpriteDecodedPlace> {
    let dx = piece.offset.x();
    let x = column(place.x, dx);
    let dy = i16::from(piece.offset.y());
    let displaced_row = || {
        add_words(place.y.cast_unsigned(), dy.cast_unsigned())
            .value
            .get()
            .cast_signed()
    };
    match clip {
        SpriteClip::Wraps => Some(
            PlanePosition {
                column: x,
                row: plane_row(displaced_row()),
            }
            .decoded(),
        ),
        SpriteClip::LeavesOut(rows) => left_out(rows, x, displaced_row()),
        SpriteClip::Parks => Some(parks(x, place.y, dy)),
        SpriteClip::Sinks => Some(sinks(x, place.y, dy)),
        SpriteClip::SinksCarryingColumn => Some(sinks(
            x,
            place.y,
            dy.strict_add(carry(piece.look.size, place.x, dx)),
        )),
    }
}

const fn column(x: i16, dx: i16) -> u16 {
    add_words(x.cast_unsigned(), dx.cast_unsigned()).value.get() % PLANE_COLUMNS
}

const fn plane_row(y: i16) -> u8 {
    let [low, _] = y.to_le_bytes();
    low
}

fn left_out(rows: SpriteSpan, column: u16, y: i16) -> Option<SpriteDecodedPlace> {
    if rows.can_hold(y) {
        Some(
            PlanePosition {
                column,
                row: plane_row(y),
            }
            .decoded(),
        )
    } else {
        None
    }
}

fn projected_row(y: i16, dy: i16, visible: &RangeInclusive<i16>) -> Option<u8> {
    let on_plane = PLANE_ROWS.contains(&y);
    let row = i16::from(plane_row(y)).strict_add(dy);
    if visible.contains(&row) == on_plane {
        Some(plane_row(row))
    } else {
        None
    }
}

fn parks(column: u16, y: i16, dy: i16) -> SpriteDecodedPlace {
    match projected_row(y, dy, &ROWS_SHOWN) {
        Some(row) => PlanePosition { column, row }.decoded(),
        None => SpriteDecodedPlace::Parked,
    }
}

fn sinks(column: u16, y: i16, row_delta: i16) -> SpriteDecodedPlace {
    match projected_row(y, row_delta, &PLANE_ROWS) {
        Some(row) => PlanePosition { column, row }.decoded(),
        None => SpriteDecodedPlace::Sunk { column },
    }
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
