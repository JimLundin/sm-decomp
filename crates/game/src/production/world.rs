use core::num::NonZeroU16;
use tilemap::{BodySpan, CellMet, RoomContent, SpanStart};
use types::{Block, Cell, GridCell, Hitbox, Pair, Span, Way, World};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    PastTheCells,
    PastTheRow,
    PerTouch,
    PastTheSpan,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorldFault {
    StandInLoop(Cell),
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "SavedWorld", into = "SavedWorld")]
pub struct MovementWorld {
    cells: tilemap::RoomCells,
    content: RoomContent,
    enemies: Vec<Hitbox>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
struct SavedWorld {
    cells: tilemap::RoomCells,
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
    pub fn new(
        cells: tilemap::RoomCells,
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

    fn validate(&self) -> Result<(), WorldFault> {
        self.terrain().validate()
    }

    #[must_use]
    pub const fn terrain(&self) -> Terrain<'_> {
        Terrain {
            cells: &self.cells,
            content: &self.content,
        }
    }

    #[must_use]
    pub const fn cells(&self) -> &tilemap::RoomCells {
        &self.cells
    }

    #[must_use]
    pub const fn content(&self) -> &RoomContent {
        &self.content
    }

    pub fn set_enemies(&mut self, enemies: Vec<Hitbox>) {
        self.enemies = enemies;
    }

    #[must_use]
    pub const fn whole(&self) -> Admitted<'_> {
        Admitted {
            world: self,
            within_rows: false,
        }
    }

    #[must_use]
    pub const fn within_rows(&self) -> Admitted<'_> {
        Admitted {
            world: self,
            within_rows: true,
        }
    }

    #[must_use]
    pub fn enemies(&self) -> &[Hitbox] {
        &self.enemies
    }

    #[must_use]
    pub fn contains(&self, at: Cell) -> bool {
        self.cells.get(at).is_some()
    }

    fn answers(&self, span: Span, rows: bool) -> impl FnMut() -> Result<Block, Refusal> + '_ {
        self.terrain().answers(span, rows)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Terrain<'a> {
    pub cells: &'a tilemap::RoomCells,
    pub content: &'a RoomContent,
}

impl<'a> Terrain<'a> {
    pub fn validate(self) -> Result<(), WorldFault> {
        let cells = self.cells;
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
                    match self.answers(Span::one(at), false)() {
                        Ok(Block::StandsFor(Some(next))) => at = next,
                        Ok(_) | Err(_) => continue 'cells,
                    }
                }
                return Err(WorldFault::StandInLoop(start));
            }
        }
        Ok(())
    }

    fn contains(self, at: Cell) -> bool {
        self.cells.get(at).is_some()
    }

    fn answers(self, span: Span, rows: bool) -> impl FnMut() -> Result<Block, Refusal> + 'a {
        let met = SpanStart::new(span.first.into())
            .zip(NonZeroU16::new(span.length.get()))
            .map_or_else(Vec::new, |(first, length)| {
                let way = match span.way {
                    types::SpanWay::Down => tilemap::SpanWay::Down,
                    types::SpanWay::Left => tilemap::SpanWay::Left,
                    types::SpanWay::Right => tilemap::SpanWay::Right,
                };
                let body = BodySpan { first, way, length };
                self.cells.meets(self.content, body)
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

impl World for Terrain<'_> {
    type Reason = Refusal;

    fn span(&self, span: Span) -> impl FnMut() -> Result<Block, Refusal> {
        self.answers(span, false)
    }

    fn lets_through(&self, _: Cell, _: Way) -> Result<bool, Refusal> {
        Err(Refusal::PerTouch)
    }

    fn solid_enemies(&self) -> &[Hitbox] {
        &[]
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
    pub(crate) fn one(&self, at: Cell) -> Result<Block, Refusal> {
        let cell = GridCell::new(at.x, at.y).ok_or(Refusal::PastTheCells)?;
        self.span(Span::one(cell))()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Admitted<'a> {
    world: &'a MovementWorld,
    within_rows: bool,
}

impl Admitted<'_> {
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
