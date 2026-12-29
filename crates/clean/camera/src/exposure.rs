use core::num::Wrapping;

use render::level_lines::{EdgeDistance, LevelLine, LevelLines, LineAxis, RoomBlock};
use serde::{Deserialize, Serialize};
use types::bounded::{add_words, subtract_words};
use types::{Fixed, Heading, Pair, Parts, Position, Side};

use crate::view::ViewPosition;

pub type HorizontalTravel = Side;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExposureTurn {
    Depart {
        service: ViewPosition,
        travel: HorizontalTravel,
    },
    Slide(ViewPosition),
    Hold,
}

impl ExposureTurn {
    #[must_use]
    pub const fn service_view(self) -> Option<ViewPosition> {
        match self {
            Self::Depart { service, .. } | Self::Slide(service) => Some(service),
            Self::Hold => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExposureState {
    pub serviced: RoomBlock,
}

const BLOCK_PIXELS: i16 = 16;

struct CrossedLines {
    column: Option<LevelLine>,
    row: Option<LevelLine>,
}

impl CrossedLines {
    fn into_lines(self) -> Option<Vec<LevelLine>> {
        match (self.column, self.row) {
            (None, None) => None,
            (Some(line), None) | (None, Some(line)) => Some(Vec::from([line])),
            (Some(column), Some(row)) => Some(Vec::from([column, row])),
        }
    }
}

impl ExposureState {
    #[must_use]
    pub fn filled(view: ViewPosition) -> Self {
        Self {
            serviced: block_of(view.position()),
        }
    }

    pub fn play(&mut self, view: ViewPosition) -> Option<LevelLines> {
        self.moved(view.position())
    }

    pub fn passage(&mut self, turn: ExposureTurn) -> Option<LevelLines> {
        match turn {
            ExposureTurn::Depart { service, travel } => {
                Some(self.set_off(service.position(), travel))
            }
            ExposureTurn::Slide(service) => self.moved(service.position()),
            ExposureTurn::Hold => None,
        }
    }

    fn moved(&mut self, service_view: Position) -> Option<LevelLines> {
        let entered = block_of(service_view);
        let serviced = self.serviced;
        let crossed = CrossedLines {
            column: crossed(LineAxis::Column, serviced, entered),
            row: crossed(LineAxis::Row, serviced, entered),
        };
        let lines = crossed.into_lines()?;
        self.serviced = entered;
        Some(LevelLines {
            service_view,
            lines,
        })
    }

    fn set_off(&mut self, service_view: Position, travel: HorizontalTravel) -> LevelLines {
        self.serviced = block_of(service_view);
        LevelLines {
            service_view,
            lines: Vec::from([line(LineAxis::Column, self.serviced, travel.heading())]),
        }
    }
}

fn crossed(axis: LineAxis, serviced: RoomBlock, entered: RoomBlock) -> Option<LevelLine> {
    let was = axis.along(serviced);
    let now = axis.along(entered);
    if was == now {
        None
    } else {
        let step = subtract_words(now.cast_unsigned(), was.cast_unsigned()).cast_signed();
        Some(line(axis, entered, travel(axis, step)))
    }
}

const fn travel(axis: LineAxis, step: i16) -> Heading {
    match (axis, step) {
        (LineAxis::Column, ..0) => Heading::Left,
        (LineAxis::Column, _) => Heading::Right,
        (LineAxis::Row, ..0) => Heading::Up,
        (LineAxis::Row, _) => Heading::Down,
    }
}

fn line(axis: LineAxis, view_block: RoomBlock, travel: Heading) -> LevelLine {
    let edge = EdgeDistance::toward(travel);
    LevelLine {
        axis,
        first_block: axis.with_along(view_block, edge_block(axis.along(view_block), edge)),
        edge,
    }
}

fn edge_block(block: i16, edge: EdgeDistance) -> i16 {
    add_words(block.cast_unsigned(), u16::from(edge.get()))
        .value
        .get()
        .cast_signed()
}

fn block_of(view: Position) -> RoomBlock {
    Pair {
        x: block(view.x),
        y: block(view.y),
    }
}

fn block(at: Fixed) -> i16 {
    let Wrapping(pixel) = at.pixel();
    pixel.cast_signed().div_euclid(BLOCK_PIXELS)
}
