use std::num::NonZeroI8;

pub use types::SpanWay;
use types::room_cell::{
    CellKind, Mark, ReactingBody, ReactingKind, ReactsTo, StandInWay, TerrainGeometry,
};
use types::{Block, Cell, GridCell, Hitbox, Span, SpanCell, Way, World};

use crate::cells::RoomCells;
use crate::content::RoomContent;
use crate::door_cells::{DoorContact, DoorRefusal};

pub(crate) const ROWS_COUNTED: u16 = 256;

const COUNT_RANGE: u32 = 32_768;

const ONE_BACK: u32 = 32_767;

impl RoomCells {
    fn span_counts(&self, span: Span) -> Vec<u32> {
        let start = u32::from(span.first.y() % ROWS_COUNTED)
            .saturating_mul(u32::from(self.width()))
            .saturating_add(u32::from(span.first.x()))
            % COUNT_RANGE;
        let step = match span.way {
            SpanWay::Right => 1,
            SpanWay::Left => ONE_BACK,
            SpanWay::Down => u32::from(self.width()),
        };
        core::iter::successors(Some(start), move |count| {
            Some(count.saturating_add(step) % COUNT_RANGE)
        })
        .take(usize::from(span.length.get()))
        .collect()
    }

    pub(crate) fn met_at(&self, content: &RoomContent, at: Cell) -> Option<SpanCell> {
        self.met(content, self.count_of(at)?)
    }

    pub(crate) fn met(&self, content: &RoomContent, count: usize) -> Option<SpanCell> {
        let cell = self.cells().get(count)?;
        let block = match cell.kind {
            CellKind::Door => match DoorContact::at(cell, content) {
                Ok(DoorContact::Passage { .. }) => Block::Air,
                Ok(DoorContact::NoPassage(_) | DoorContact::NotDoor) | Err(_) => Block::Solid,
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
        };
        Some(SpanCell {
            cell: self.cell_at(count)?,
            block,
        })
    }

    pub(crate) fn stands_for(&self, count: usize, way: StandInWay, mark: &Mark) -> Option<Cell> {
        let &Mark::Reach(reach) = mark else {
            return None;
        };
        let distance = isize::from(NonZeroI8::new(reach)?.get());
        let target = match way {
            StandInWay::Across => count.checked_add_signed(distance)?,
            StandInWay::Down => {
                count.checked_add_signed(distance.checked_mul(isize::from(self.width()))?)?
            }
        };
        self.cell_at(target)
    }
}

#[must_use]
pub(crate) const fn by_kind(kind: CellKind) -> Block {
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
    OutsideInsidePoint(GridCell),
    MissingTouchAnswer(Cell),
}

pub const fn admit_scroll_inside(cell: GridCell) -> Result<(), MotionRefusal> {
    if cell.x() >= ROWS_COUNTED || cell.y() >= ROWS_COUNTED {
        Err(MotionRefusal::OutsideInsidePoint(cell))
    } else {
        Ok(())
    }
}

pub struct RoomWorld<'a> {
    pub cells: &'a RoomCells,
    pub content: &'a RoomContent,
    pub enemies: &'a [Hitbox],
}

impl RoomWorld<'_> {
    pub fn door_contacts(
        &self,
        reached: impl IntoIterator<Item = Cell>,
    ) -> Result<Vec<DoorContact>, DoorRefusal> {
        self.cells.door_contacts(self.content, reached)
    }
}

impl World for RoomWorld<'_> {
    type Reason = MotionRefusal;

    fn span(&self, span: Span) -> impl FnMut() -> Result<SpanCell, Self::Reason> {
        let mut counts = self.cells.span_counts(span).into_iter();
        move || {
            counts
                .next()
                .and_then(|count| usize::try_from(count).ok())
                .and_then(|count| self.cells.met(self.content, count))
                .ok_or(MotionRefusal::Outside)
        }
    }

    fn lets_through(&self, cell: Cell, _: Way) -> Result<types::TouchPassage, Self::Reason> {
        Err(MotionRefusal::MissingTouchAnswer(cell))
    }

    fn solid_enemies(&self) -> &[Hitbox] {
        self.enemies
    }
}
