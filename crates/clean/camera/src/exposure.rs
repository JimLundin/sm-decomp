use render::level_lines::{EdgeDistance, LevelLine, LevelLines, LineAxis, RoomBlock};
use serde::{Deserialize, Serialize};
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

const LINE_ORDER: [LineAxis; 2] = [LineAxis::Column, LineAxis::Row];

impl ExposureState {
    #[must_use]
    pub fn filled(view: ViewPosition) -> Self {
        Self {
            serviced: block_of(view.0),
        }
    }

    pub fn play(&mut self, view: ViewPosition) -> Option<LevelLines> {
        self.moved(view.0)
    }

    pub fn passage(&mut self, turn: ExposureTurn) -> Option<LevelLines> {
        match turn {
            ExposureTurn::Depart { service, travel } => Some(self.set_off(service.0, travel)),
            ExposureTurn::Slide(service) => self.moved(service.0),
            ExposureTurn::Hold => None,
        }
    }

    fn moved(&mut self, service_view: Position) -> Option<LevelLines> {
        let entered = block_of(service_view);
        let lines: Vec<LevelLine> = LINE_ORDER
            .iter()
            .filter_map(|&axis| self.crossed(axis, entered))
            .collect();
        if lines.is_empty() {
            None
        } else {
            Some(LevelLines {
                service_view,
                lines,
            })
        }
    }

    fn crossed(&mut self, axis: LineAxis, entered: RoomBlock) -> Option<LevelLine> {
        let was = axis.along(self.serviced);
        let now = axis.along(entered);
        if was == now {
            return None;
        }
        self.serviced = axis.moved_along(self.serviced, |_| now);
        Some(line(axis, entered, travel(axis, now.wrapping_sub(was))))
    }

    fn set_off(&mut self, service_view: Position, travel: HorizontalTravel) -> LevelLines {
        self.serviced = block_of(service_view);
        LevelLines {
            service_view,
            lines: vec![line(LineAxis::Column, self.serviced, travel.heading())],
        }
    }
}

const fn travel(axis: LineAxis, step: i16) -> Heading {
    match (axis, step.is_negative()) {
        (LineAxis::Column, false) => Heading::Right,
        (LineAxis::Column, true) => Heading::Left,
        (LineAxis::Row, false) => Heading::Down,
        (LineAxis::Row, true) => Heading::Up,
    }
}

fn line(axis: LineAxis, view_block: RoomBlock, travel: Heading) -> LevelLine {
    let edge = EdgeDistance::toward(travel);
    LevelLine {
        axis,
        first_block: axis.moved_along(view_block, |block| {
            block.wrapping_add(i16::from(edge.get()))
        }),
        edge,
    }
}

fn block_of(view: Position) -> RoomBlock {
    Pair {
        x: block(view.x),
        y: block(view.y),
    }
}

fn block(at: Fixed) -> i16 {
    at.pixel().0.cast_signed().div_euclid(BLOCK_PIXELS)
}
