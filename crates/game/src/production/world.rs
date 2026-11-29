//! What her motion meets of the room: the clean blocks model's cells and the room's content,
//! asked a span at a time.
//!
//! samus-movement asks about a span of her body (`types::Span`, `HerMotionAsksSpans`); the world
//! hands it to the blocks (`RoomCells::meets`) and answers its cells back one per call as she
//! reads them. Residual (#1091): world-blocks keeps its own `BodySpan`, so the span converts to
//! it once per question; that step makes world-blocks ask the shared span. A cell the model
//! counts past the room's cells, or a touch of a cell the blocks answer per touch, has no
//! producer here: the world refuses it (`TheRoomRefuses`), and the step's refusal reaches the
//! caller as its typed fault.

use core::num::NonZeroU16;
use types::{Block, Cell, GridCell, Hitbox, Pair, Span, Way, World};
use world_blocks::{BodySpan, CellMet, RoomContent, SpanStart};

/// Why her motion's world refuses a question (`TheRoomRefuses`): no producer here answers it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// A cell the model counts past the room's cells (`PastTheEdges`): the original reads earlier
    /// memory there, which nothing supplies.
    PastTheCells,
    /// A cell past its row's end, which the blocks answer as the next row's (`PastTheEdges`): a
    /// scope that admits only the room's grid refuses it ([`MovementWorld::within_rows`]).
    PastTheRow,
    /// A touch of a cell the blocks answer per touch (`AnswersToHerMotion`): its answer is the
    /// blocks' step's, and no request sender feeds it her touches (#1023). An item's cell is one
    /// until W3.
    PerTouch,
    /// A cell read past the span's length, which `types::World` rules out.
    PastTheSpan,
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
                let Some(mut at) = GridCell::new(x, y) else {
                    continue 'cells;
                };
                for _ in 0..=count {
                    match self.span(Span::one(at))() {
                        Ok(Block::StandsFor(Some(next))) => at = next,
                        Ok(_) | Err(_) => continue 'cells,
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

    /// This world as a scope admits it: every cell the blocks answer.
    #[must_use]
    pub const fn whole(&self) -> Admitted<'_> {
        Admitted {
            world: self,
            within_rows: false,
        }
    }

    /// This world for a scope that admits only the room's grid: a cell past its row's end is
    /// refused too ([`Refusal::PastTheRow`]).
    #[must_use]
    pub const fn within_rows(&self) -> Admitted<'_> {
        Admitted {
            world: self,
            within_rows: true,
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

    /// The blocks' answers to `span`, one cell per call in its order; `rows` refuses a cell past
    /// its row's end.
    fn answers(&self, span: Span, rows: bool) -> impl FnMut() -> Result<Block, Refusal> + '_ {
        // `GridCell` and `SpanStart` hold the same cells, 0 to 4,095, and `SpanLength` is 1 or
        // more, so the conversion always holds.
        let met = SpanStart::new(span.first.into())
            .zip(NonZeroU16::new(span.length.get()))
            .map_or_else(Vec::new, |(first, length)| {
                let way = match span.way {
                    types::SpanWay::Down => world_blocks::SpanWay::Down,
                    types::SpanWay::Left => world_blocks::SpanWay::Left,
                    types::SpanWay::Right => world_blocks::SpanWay::Right,
                };
                let body = BodySpan { first, way, length };
                self.cells.meets(&self.content, body)
            });
        let mut cells = met.into_iter();
        let mut at = Cell::from(span.first);
        move || {
            let here = at;
            at = match span.way {
                types::SpanWay::Down => Pair {
                    x: at.x,
                    y: at.y.wrapping_add(1),
                },
                types::SpanWay::Left => Pair {
                    x: at.x.wrapping_sub(1),
                    y: at.y,
                },
                types::SpanWay::Right => Pair {
                    x: at.x.wrapping_add(1),
                    y: at.y,
                },
            };
            match cells.next().ok_or(Refusal::PastTheSpan)? {
                CellMet::Room(_) if rows && !self.contains(here) => Err(Refusal::PastTheRow),
                CellMet::Room(block) => Ok(block),
                CellMet::Outside => Err(Refusal::PastTheCells),
            }
        }
    }
}

impl World for MovementWorld {
    type Reason = Refusal;

    fn span(&self, span: Span) -> impl FnMut() -> Result<Block, Refusal> {
        self.answers(span, false)
    }

    fn lets_through(&self, _: Cell, _: Way) -> Result<bool, Refusal> {
        Err(Refusal::PerTouch)
    }

    fn solid_enemies(&self) -> &[Hitbox] {
        &self.enemies
    }
}

#[cfg(test)]
impl MovementWorld {
    /// What her motion meets of the one cell `at`, or its refusal.
    pub(crate) fn one(&self, at: Cell) -> Result<Block, Refusal> {
        let cell = GridCell::new(at.x, at.y).ok_or(Refusal::PastTheCells)?;
        self.span(Span::one(cell))()
    }
}

/// A [`MovementWorld`] as a scope admits it: whole, or only the room's grid.
#[derive(Clone, Copy, Debug)]
pub struct Admitted<'a> {
    world: &'a MovementWorld,
    within_rows: bool,
}

impl Admitted<'_> {
    /// The world inside.
    #[must_use]
    pub const fn world(&self) -> &MovementWorld {
        self.world
    }
}

impl World for Admitted<'_> {
    type Reason = Refusal;

    fn span(&self, span: Span) -> impl FnMut() -> Result<Block, Refusal> {
        self.world.answers(span, self.within_rows)
    }

    fn lets_through(&self, at: Cell, _: Way) -> Result<bool, Refusal> {
        let refusal = if self.within_rows && !self.world.contains(at) {
            Refusal::PastTheRow
        } else {
            Refusal::PerTouch
        };
        Err(refusal)
    }

    fn solid_enemies(&self) -> &[Hitbox] {
        &self.world.enemies
    }
}

#[cfg(test)]
mod tests;
