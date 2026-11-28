//! What her motion meets of the room: the clean blocks model's cells and the room's content,
//! asked one cell at a time.
//!
//! samus-movement asks about one cell at a time (`types::World::block`), so each question is a
//! span of one cell (`world_blocks::BodySpan`); spans reach production once samus-movement asks
//! about them (#1062). A question the model answers as outside the room, or a touch of a cell
//! the blocks answer per touch, has no producer here: the world's questions (`Asking`) record
//! the first one, and the caller raises it as typed Unsupported once the movement step returns.

use core::cell::Cell as Recorded;
use core::num::NonZeroU16;
use types::{Block, Cell, Hitbox, Pair, Way, World};
use world_blocks::{BodySpan, CellMet, RoomContent, SpanStart, SpanWay};

/// A question of her motion that no producer here answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Unanswered {
    /// A cell the model counts past the room's cells (`PastTheEdges`): the original reads earlier
    /// memory there, which nothing supplies.
    Outside(Cell),
    /// A touch of a cell the blocks answer per touch (`AnswersToHerMotion`): its answer is the
    /// blocks' step's, and no request sender feeds it her touches (#1023). An item's cell is one
    /// until W3.
    Touch(Cell),
}

/// Why the room's cells can't be her motion's world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorldFault {
    /// A stand-in chain loops, which `types::World` rules out.
    StandInLoop(Cell),
}

/// The blocks' cells and the room's content, with the solid actors' boxes in their order. It
/// loads only through [`MovementWorld::new`].
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "SavedWorld", into = "SavedWorld")]
pub struct MovementWorld {
    cells: world_blocks::RoomCells,
    content: RoomContent,
    enemies: Vec<Hitbox>,
}

/// A [`MovementWorld`] as it saves, loaded back through its check.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
struct SavedWorld {
    cells: world_blocks::RoomCells,
    content: RoomContent,
    enemies: Vec<Hitbox>,
}

impl TryFrom<SavedWorld> for MovementWorld {
    type Error = &'static str;

    fn try_from(saved: SavedWorld) -> Result<Self, Self::Error> {
        Self::new(saved.cells, saved.content, saved.enemies)
            .map_err(|_| "a stand-in chain of the saved world loops")
    }
}

impl From<MovementWorld> for SavedWorld {
    fn from(world: MovementWorld) -> Self {
        Self {
            cells: world.cells,
            content: world.content,
            enemies: world.enemies,
        }
    }
}

impl MovementWorld {
    /// Her motion's world over `cells` and `content`, with the solid actors `enemies`.
    ///
    /// # Errors
    /// A stand-in chain that loops.
    pub fn new(
        cells: world_blocks::RoomCells,
        content: RoomContent,
        enemies: Vec<Hitbox>,
    ) -> Result<Self, WorldFault> {
        let world = Self {
            cells,
            content,
            enemies,
        };
        world.validate()?;
        Ok(world)
    }

    /// `types::World`'s contract: no stand-in chain loops.
    fn validate(&self) -> Result<(), WorldFault> {
        let cells = &self.cells;
        let width = u16::from(cells.width());
        let count = cells.cells().len();
        let height = u16::try_from(cells.height()).unwrap_or(u16::MAX);
        for y in 0..height {
            'cells: for x in 0..width {
                let start = Pair { x, y };
                let mut at = start;
                for _ in 0..=count {
                    match self.meets(at) {
                        Some(CellMet::Room(Block::StandsFor(Some(next)))) => at = next,
                        Some(_) | None => continue 'cells,
                    }
                }
                return Err(WorldFault::StandInLoop(start));
            }
        }
        Ok(())
    }

    /// The blocks' cells.
    #[must_use]
    pub const fn cells(&self) -> &world_blocks::RoomCells {
        &self.cells
    }

    /// The room's content.
    #[must_use]
    pub const fn content(&self) -> &RoomContent {
        &self.content
    }

    /// Replace the solid actors' boxes.
    pub fn set_enemies(&mut self, enemies: Vec<Hitbox>) {
        self.enemies = enemies;
    }

    /// Her motion's questions of this world, the first that no producer answers recorded.
    #[must_use]
    pub const fn asking(&self) -> Asking<'_> {
        Asking {
            world: self,
            unanswered: Recorded::new(None),
        }
    }

    /// The solid actors' boxes, in their order.
    #[must_use]
    pub fn enemies(&self) -> &[Hitbox] {
        &self.enemies
    }

    /// Whether `at` is one of the room's cells.
    #[must_use]
    pub fn contains(&self, at: Cell) -> bool {
        self.cells.get(at).is_some()
    }

    /// A room setup replaces a cell's kind with a plain solid block, its mark and look kept: the
    /// shaft entry's (#1038).
    pub(crate) fn close(&mut self, at: Cell) -> Option<()> {
        self.cells.get_mut(at)?.kind = types::room_cell::CellKind::Solid;
        Some(())
    }

    /// What the model says her motion meets of the one-cell span at `at`.
    fn meets(&self, at: Cell) -> Option<CellMet> {
        let span = BodySpan {
            first: SpanStart::new(at)?,
            way: SpanWay::Right,
            length: NonZeroU16::MIN,
        };
        self.cells.meets(&self.content, span).first().copied()
    }
}

/// Her motion's questions of a [`MovementWorld`], with the first that no producer answers.
#[derive(Debug)]
pub struct Asking<'a> {
    world: &'a MovementWorld,
    unanswered: Recorded<Option<Unanswered>>,
}

impl Asking<'_> {
    /// The first question asked that no producer answers.
    #[must_use]
    pub const fn unanswered(&self) -> Option<Unanswered> {
        self.unanswered.get()
    }

    /// Whether `at` is one of the room's cells.
    #[must_use]
    pub fn contains(&self, at: Cell) -> bool {
        self.world.contains(at)
    }

    fn record(&self, unanswered: Unanswered) {
        if self.unanswered.get().is_none() {
            self.unanswered.set(Some(unanswered));
        }
    }
}

impl World for Asking<'_> {
    fn block(&self, at: Cell) -> Block {
        match self.world.meets(at) {
            Some(CellMet::Room(block)) => block,
            Some(CellMet::Outside) | None => {
                self.record(Unanswered::Outside(at));
                Block::Air
            }
        }
    }

    fn lets_through(&self, at: Cell, _: Way) -> bool {
        self.record(Unanswered::Touch(at));
        false
    }

    fn solid_enemies(&self) -> &[Hitbox] {
        &self.world.enemies
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::production::tests::{cell, content};
    use types::room_cell::{CellKind, Mark, ReactingBody, ReactingKind, ReactsTo, StandInWay};
    use world_blocks::{RoomCells, SlopeShape};

    fn world(
        width: u8,
        cells: Vec<types::room_cell::RoomCell>,
    ) -> Result<MovementWorld, WorldFault> {
        MovementWorld::new(
            RoomCells::new(width, cells).unwrap(),
            content(SlopeShape::Square([[true; 2]; 2])),
            Vec::new(),
        )
    }

    fn reaching(way: StandInWay, reach: i8) -> types::room_cell::RoomCell {
        let mut stand_in = cell(CellKind::StandIn(way));
        stand_in.mark = Mark::Reach(reach);
        stand_in
    }

    #[test]
    fn a_stand_in_chain_that_loops_is_refused() {
        let across = StandInWay::Across;
        let looped = world(2, vec![reaching(across, 1), reaching(across, -1)]);
        assert_eq!(looped, Err(WorldFault::StandInLoop(Pair { x: 0, y: 0 })));
        let ended = world(2, vec![reaching(across, 1), cell(CellKind::Solid)]).unwrap();
        assert_eq!(
            ended.asking().block(Pair { x: 0, y: 0 }),
            Block::StandsFor(Some(Pair { x: 1, y: 0 }))
        );
    }

    #[test]
    fn a_saved_world_loads_only_through_its_stand_in_check() {
        let across = StandInWay::Across;
        let saved = |cells| SavedWorld {
            cells: RoomCells::new(2, cells).unwrap(),
            content: content(SlopeShape::Square([[true; 2]; 2])),
            enemies: Vec::new(),
        };
        let looped = saved(vec![reaching(across, 1), reaching(across, -1)]);
        assert!(MovementWorld::try_from(looped).is_err());
        let ended = saved(vec![reaching(across, 1), cell(CellKind::Solid)]);
        let world = MovementWorld::try_from(ended).unwrap();
        assert_eq!(
            MovementWorld::try_from(SavedWorld::from(world.clone())),
            Ok(world)
        );
    }

    #[test]
    fn a_cell_past_a_rows_end_is_the_next_rows_and_one_past_the_cells_is_unanswered() {
        let world = world(
            2,
            vec![
                cell(CellKind::Air),
                cell(CellKind::Air),
                cell(CellKind::Solid),
                cell(CellKind::Air),
            ],
        )
        .unwrap();
        let asking = world.asking();
        assert_eq!(asking.block(Pair { x: 2, y: 0 }), Block::Solid);
        assert_eq!(asking.unanswered(), None);
        asking.block(Pair { x: 0, y: 2 });
        asking.block(Pair { x: 1, y: 2 });
        assert_eq!(
            asking.unanswered(),
            Some(Unanswered::Outside(Pair { x: 0, y: 2 }))
        );
    }

    #[test]
    fn a_touch_of_an_answered_cell_is_unanswered() {
        let bomb_block = CellKind::Reacting(ReactingKind {
            reacts_to: ReactsTo::Bombs,
            body: ReactingBody::Block,
        });
        let world = world(1, vec![cell(bomb_block)]).unwrap();
        let asking = world.asking();
        let at = Pair { x: 0, y: 0 };
        assert_eq!(asking.block(at), Block::Answered);
        assert!(!asking.lets_through(at, Way::Look));
        assert_eq!(asking.unanswered(), Some(Unanswered::Touch(at)));
    }
}
