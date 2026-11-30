use core::num;

use types::room_cell::{CellKind, Mark, ReactingBody, ReactingKind, ReactsTo, StandInWay};
use types::{Block, Cell, Flip, GridCell, Pair, Slope, SlopeFaces};

use crate::cells::RoomCells;
use crate::content::{DoorLeads, RoomContent, SlopeShape};

const LAST_QUESTION_CELL: u16 = 4_095;

const ROWS_COUNTED: u32 = 256;

const COUNT_RANGE: u32 = 32_768;

const ONE_BACK: u32 = 32_767;

const FAR_PAST: u8 = 17;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpanStart(Pair<u16>);

impl SpanStart {
    #[must_use]
    pub const fn new(at: Pair<u16>) -> Option<Self> {
        if at.x <= LAST_QUESTION_CELL && at.y <= LAST_QUESTION_CELL {
            Some(Self(at))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn get(self) -> Pair<u16> {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpanWay {
    Down,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BodySpan {
    pub first: SpanStart,
    pub way: SpanWay,
    pub length: num::NonZeroU16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellMet {
    Room(Block),
    Outside,
}

impl RoomCells {
    #[must_use]
    pub fn meets(&self, content: &RoomContent, span: BodySpan) -> Vec<CellMet> {
        let first = span.first.get();
        let start = (u32::from(first.y) % ROWS_COUNTED)
            .saturating_mul(u32::from(self.width()))
            .saturating_add(u32::from(first.x))
            % COUNT_RANGE;
        let step = match span.way {
            SpanWay::Right => 1,
            SpanWay::Left => ONE_BACK,
            SpanWay::Down => u32::from(self.width()),
        };
        core::iter::successors(Some(start), |count| {
            Some(count.saturating_add(step) % COUNT_RANGE)
        })
        .take(usize::from(span.length.get()))
        .map(|count| self.met_at(content, count))
        .collect()
    }

    fn met_at(&self, content: &RoomContent, count: u32) -> CellMet {
        usize::try_from(count)
            .ok()
            .and_then(|count| self.met(content, count))
            .map_or(CellMet::Outside, CellMet::Room)
    }

    pub(crate) fn met(&self, content: &RoomContent, count: usize) -> Option<Block> {
        let cell = self.cells().get(count)?;
        Some(match cell.kind {
            CellKind::Door => door(content, &cell.mark),
            CellKind::Slope => slope(content, &cell.mark),
            CellKind::StandIn(way) => Block::StandsFor(
                self.stands_for(count, way, &cell.mark)
                    .and_then(|target| GridCell::new(target.x, target.y)),
            ),
            CellKind::Air
            | CellKind::AirWithSpikes
            | CellKind::GrappleBlock
            | CellKind::PlainAir
            | CellKind::Reacting(_)
            | CellKind::Solid
            | CellKind::Spikes => by_kind(cell.kind),
        })
    }

    fn stands_for(&self, count: usize, way: StandInWay, mark: &Mark) -> Option<Cell> {
        let Mark::Reach(reach) = *mark else {
            return None;
        };
        if reach == 0 {
            return None;
        }
        let reach = isize::from(reach);
        let target = match way {
            StandInWay::Across => count.checked_add_signed(reach)?,
            StandInWay::Down => {
                count.checked_add_signed(reach.checked_mul(isize::from(self.width()))?)?
            }
        };
        self.cell_at(target)
    }
}

#[must_use]
pub const fn by_kind(kind: CellKind) -> Block {
    match kind {
        CellKind::Air
        | CellKind::AirWithSpikes
        | CellKind::PlainAir
        | CellKind::Reacting(ReactingKind {
            body: ReactingBody::Air,
            ..
        }) => Block::Air,
        CellKind::GrappleBlock
        | CellKind::Solid
        | CellKind::Spikes
        | CellKind::Door
        | CellKind::Slope
        | CellKind::Reacting(ReactingKind {
            reacts_to: ReactsTo::Shots,
            body: ReactingBody::Block,
        }) => Block::Solid,
        CellKind::Reacting(ReactingKind {
            reacts_to: ReactsTo::Bombs | ReactsTo::Touches,
            body: ReactingBody::Block,
        }) => Block::Answered,
        CellKind::StandIn(_) => Block::StandsFor(None),
    }
}

fn door(content: &RoomContent, mark: &Mark) -> Block {
    let Mark::Door(mark) = mark else {
        return Block::Solid;
    };
    match content.door(mark.door) {
        Some(DoorLeads::ToAnotherRoom) => Block::Air,
        Some(DoorLeads::Nowhere) | None => Block::Solid,
    }
}

fn slope(content: &RoomContent, mark: &Mark) -> Block {
    let Mark::Slope(mark) = mark else {
        return Block::Solid;
    };
    let across = matches!(mark.flip, Flip::Across | Flip::Both);
    let down = matches!(mark.flip, Flip::Down | Flip::Both);
    match content.slope(mark.shape) {
        Some(SlopeShape::Square(quarters)) => {
            Block::Stepped(mirrored(quarters, down).map(|row| mirrored(row, across)))
        }
        Some(SlopeShape::Surface { depths, factor }) => {
            let mut depth = depths.map(|depth| num::Wrapping(u16::from(depth.get().min(FAR_PAST))));
            if across {
                depth.reverse();
            }
            Block::Slope(Slope {
                faces: if down {
                    SlopeFaces::Ceiling
                } else {
                    SlopeFaces::Floor
                },
                depth,
                factor,
            })
        }
        None => Block::Solid,
    }
}

const fn mirrored<T: Copy>([first, second]: [T; 2], flipped: bool) -> [T; 2] {
    if flipped {
        [second, first]
    } else {
        [first, second]
    }
}
