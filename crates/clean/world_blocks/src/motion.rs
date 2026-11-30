use core::num;

pub use types::SpanWay;
use types::room_cell::{
    CellKind, Mark, ReactingBody, ReactingKind, ReactsTo, StandInWay, TerrainGeometry,
};
use types::{Block, Cell, DoorwayId, GridCell, Hitbox, Pair, Span, Way, World};

use crate::cells::RoomCells;
use crate::content::RoomContent;
use crate::door_cells::{DoorContact, DoorRefusal};

const LAST_QUESTION_CELL: u16 = 4_095;

const ROWS_COUNTED: u32 = 256;

const COUNT_RANGE: u32 = 32_768;

const ONE_BACK: u32 = 32_767;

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
        self.span_counts(span.first.get(), span.way, span.length.get())
            .map(|count| self.met_at(content, count))
            .collect()
    }

    fn span_counts(
        &self,
        first: Cell,
        way: SpanWay,
        length: u16,
    ) -> impl Iterator<Item = u32> + use<> {
        let start = (u32::from(first.y) % ROWS_COUNTED)
            .saturating_mul(u32::from(self.width()))
            .saturating_add(u32::from(first.x))
            % COUNT_RANGE;
        let step = match way {
            SpanWay::Right => 1,
            SpanWay::Left => ONE_BACK,
            SpanWay::Down => u32::from(self.width()),
        };
        core::iter::successors(Some(start), move |count| {
            Some(count.saturating_add(step) % COUNT_RANGE)
        })
        .take(usize::from(length))
    }

    fn met_at(&self, content: &RoomContent, count: u32) -> CellMet {
        usize::try_from(count)
            .ok()
            .and_then(|count| self.met(content, count))
            .map_or(CellMet::Outside, CellMet::Room)
    }

    pub(crate) fn met(&self, content: &RoomContent, count: usize) -> Option<Block> {
        self.live_block(content, count)
            .unwrap_or(Some(Block::Solid))
    }

    fn live_block(
        &self,
        content: &RoomContent,
        count: usize,
    ) -> Result<Option<Block>, DoorRefusal> {
        let Some(cell) = self.cells().get(count) else {
            return Ok(None);
        };
        Ok(Some(match cell.kind {
            CellKind::Door => match DoorContact::at(cell, content)? {
                DoorContact::Passage { .. } => Block::Air,
                DoorContact::NoPassage(_) | DoorContact::NotDoor => Block::Solid,
            },
            CellKind::Slope => match cell.mark {
                Mark::Slope(mark) => match mark.geometry {
                    TerrainGeometry::Quarters(quarters) => Block::Stepped(quarters),
                    TerrainGeometry::Surface(surface) => Block::Slope(surface),
                },
                Mark::Number(_) | Mark::Door(_) | Mark::Reach(_) | Mark::Reacting(_) => {
                    Block::Solid
                }
            },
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
        }))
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotionRefusal {
    Outside,
    Door(DoorRefusal),
    MissingTouchAnswer(Cell),
}

pub struct RoomWorld<'a, F> {
    pub cells: &'a RoomCells,
    pub content: &'a RoomContent,
    pub enemies: &'a [Hitbox],
    pub answer_touch: F,
}

impl<F> RoomWorld<'_, F> {
    pub fn door_passage(
        &self,
        reached: impl IntoIterator<Item = Cell>,
    ) -> Result<Option<DoorwayId>, DoorRefusal> {
        self.cells.door_passage(self.content, reached)
    }
}

impl<F: Fn(Cell, Way) -> Result<bool, MotionRefusal>> World for RoomWorld<'_, F> {
    type Reason = MotionRefusal;

    fn span(&self, span: Span) -> impl FnMut() -> Result<Block, Self::Reason> {
        let mut counts = self
            .cells
            .span_counts(span.first.into(), span.way, span.length.get());
        move || {
            let count = counts
                .next()
                .and_then(|count| usize::try_from(count).ok())
                .ok_or(MotionRefusal::Outside)?;
            self.cells
                .live_block(self.content, count)
                .map_err(MotionRefusal::Door)?
                .ok_or(MotionRefusal::Outside)
        }
    }

    fn lets_through(&self, cell: Cell, way: Way) -> Result<bool, Self::Reason> {
        (self.answer_touch)(cell, way)
    }

    fn solid_enemies(&self) -> &[Hitbox] {
        self.enemies
    }
}
