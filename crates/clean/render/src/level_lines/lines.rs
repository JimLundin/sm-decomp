use serde::{Deserialize, Serialize};
use types::bounded::Bounded;
use types::{Heading, Pair, Position};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LineAxis {
    Column,
    Row,
}

const COLUMN_BLOCKS: u16 = 16;
const ROW_BLOCKS: u16 = 17;

impl LineAxis {
    #[must_use]
    pub const fn blocks(self) -> u16 {
        match self {
            Self::Column => COLUMN_BLOCKS,
            Self::Row => ROW_BLOCKS,
        }
    }

    #[must_use]
    pub const fn along<T: Copy>(self, pair: Pair<T>) -> T {
        match self {
            Self::Column => pair.x,
            Self::Row => pair.y,
        }
    }

    #[must_use]
    pub fn moved_along<T: Copy>(self, pair: Pair<T>, along: impl FnOnce(T) -> T) -> Pair<T> {
        match self {
            Self::Column => Pair {
                x: along(pair.x),
                y: pair.y,
            },
            Self::Row => Pair {
                x: pair.x,
                y: along(pair.y),
            },
        }
    }
}

const RIGHT_EDGE: u16 = 16;
const LEFT_EDGE: u16 = 0;
const DOWN_EDGE: u16 = 15;
const UP_EDGE: u16 = 1;

types::bounded_quantity! {
    pub struct EdgeDistance(Bounded<u8, LEFT_EDGE, RIGHT_EDGE>) as u8;
}

impl EdgeDistance {
    #[must_use]
    pub const fn toward(travel: Heading) -> Self {
        match travel {
            Heading::Right => Self(Bounded::constant::<RIGHT_EDGE>()),
            Heading::Left => Self(Bounded::constant::<LEFT_EDGE>()),
            Heading::Down => Self(Bounded::constant::<DOWN_EDGE>()),
            Heading::Up => Self(Bounded::constant::<UP_EDGE>()),
        }
    }
}

pub type RoomBlock = Pair<i16>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LevelLine {
    pub axis: LineAxis,
    pub first_block: RoomBlock,
    pub edge: EdgeDistance,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LevelLines {
    pub service_view: Position,
    pub lines: Vec<LevelLine>,
}
