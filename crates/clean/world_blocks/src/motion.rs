//! The room's cells to her motion (spec §9): what her motion meets of each cell of a span of her
//! body (`WhatHerMotionMeets`), a door's cell (`DoorCells`), a slope cell (`SlopeCells`) and a
//! stand-in (`StandIns`), and which cell a span reaches past the room's edges (`PastTheEdges`).

use core::num;

use types::room_cell::{CellKind, Mark, ReactingBody, ReactingKind, ReactsTo, StandInWay};
use types::{Block, Cell, Flip, GridCell, Pair, Slope, SlopeFaces};

use crate::cells::RoomCells;
use crate::content::{DoorLeads, RoomContent, SlopeShape};

/// `PastTheEdges`: the last cell a question's first cell may name along either axis: 4,095 (a
/// pixel position, 0 to 65,535, divided by 16).
const LAST_QUESTION_CELL: u16 = 4_095;

/// `PastTheEdges`: the rows the count tells apart: a first cell's row counts mod 256.
const ROWS_COUNTED: u32 = 256;

/// `PastTheEdges`: the count runs mod 32,768.
const COUNT_RANGE: u32 = 32_768;

/// `PastTheEdges`: one step back in the count: 32,767, which is less 1 mod 32,768.
const ONE_BACK: u32 = 32_767;

/// `SlopeCells`: a surface's depth from 17 on is 17, a column far past the cell.
const FAR_PAST: u8 = 17;

/// A span's first cell, as her motion names it: `(x, y)`, each 0 to 4,095.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpanStart(Pair<u16>);

impl SpanStart {
    /// The first cell `at`, if each of its coordinates is 0 to 4,095.
    #[must_use]
    pub const fn new(at: Pair<u16>) -> Option<Self> {
        if at.x <= LAST_QUESTION_CELL && at.y <= LAST_QUESTION_CELL {
            Some(Self(at))
        } else {
            None
        }
    }

    /// The cell it names.
    #[must_use]
    pub const fn get(self) -> Pair<u16> {
        self.0
    }
}

/// The way a span of her body steps through the room.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpanWay {
    /// Down a column.
    Down,
    /// Leftward along a row.
    Left,
    /// Rightward along a row.
    Right,
}

/// One of her motion's questions: a span of her body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BodySpan {
    /// Its first cell.
    pub first: SpanStart,
    /// The way it steps.
    pub way: SpanWay,
    /// Its length, 1 or more cells.
    pub length: num::NonZeroU16,
}

/// What her motion meets of one cell of a span.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellMet {
    /// A cell of the room, met as this.
    Room(Block),
    /// A cell outside the room, which is the caller's (§8).
    Outside,
}

impl RoomCells {
    /// `WhatHerMotionMeets`: what her motion meets of each cell of `span`, in its order, as the
    /// cells are now: each cell the count reaches (`PastTheEdges`), met as its kind says.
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

    /// `PastTheEdges` (a quirk): the cell at `count` in the room's reading order is met as its
    /// kind says; a count of `width × height` or more is outside the room.
    fn met_at(&self, content: &RoomContent, count: u32) -> CellMet {
        usize::try_from(count)
            .ok()
            .and_then(|count| self.met(content, count))
            .map_or(CellMet::Outside, CellMet::Room)
    }

    /// `WhatHerMotionMeets`: what her motion meets of the room's cell at `count` in its reading
    /// order, as its kind says; none past the room's cells.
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

    /// `StandIns`: the cell a stand-in at `count` in the room's reading order stands for, by its
    /// way and its mark's reach `r`: along the row, `r` places on in the reading order (back for
    /// `r < 0`), so one at a row's end can stand for a cell of the next or the previous row; down
    /// its column, `r` rows down (up for `r < 0`). A reach of 0 stands for none. The room's loading
    /// refuses a stand-in that names a cell outside the room, or a mark that gives no reach (R2):
    /// the model has it stand for none.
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

/// `WhatHerMotionMeets`: a cell of a kind that is air or solid to her whatever its mark, or one
/// answered per touch: every air kind, reacting or not, is air; a grapple block, a shot block,
/// a solid block and spikes are solid by any way; a bomb block and a touch block are answered
/// per touch (`AnswersToHerMotion`), and a touch block marked `Other` by its part. A door, a
/// slope and a stand-in read their marks (`DoorCells`, `SlopeCells`, `StandIns`); here, without
/// one, a door and a slope stop her and a stand-in stands for none.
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

/// `DoorCells`: a door's cell is air when its door leads to another room, and stops her when it
/// leads nowhere (a lift's way out, whose signal is R1's) or when its mark names a place past the
/// room's doors (a difference LEGACY names). A door's cell without a door's mark, which the room
/// never gives, stops her too.
fn door(content: &RoomContent, mark: &Mark) -> Block {
    let Mark::Door(mark) = mark else {
        return Block::Solid;
    };
    match content.door(mark.door) {
        Some(DoorLeads::ToAnotherRoom) => Block::Air,
        Some(DoorLeads::Nowhere) | None => Block::Solid,
    }
}

/// `SlopeCells`: a slope cell meets her motion as the shape its mark names, mirrored by its
/// flips. A slope cell without a slope's mark, which the room never gives, stops her.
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

/// `SlopeCells`: a pair of a square's quarters, swapped when the cell is flipped their way: left
/// and right across, upper and lower down.
const fn mirrored<T: Copy>([first, second]: [T; 2], flipped: bool) -> [T; 2] {
    if flipped {
        [second, first]
    } else {
        [first, second]
    }
}
