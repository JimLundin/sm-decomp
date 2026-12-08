use tilemap::{MotionRefusal, RoomContent, RoomWorld};
use types::{Block, Cell, GridCell, Hitbox, Pair, Span, Way, World};

pub type Room<'a> = RoomWorld<'a, fn(Cell, Way) -> Result<bool, MotionRefusal>>;

#[must_use]
pub const fn room<'a>(
    cells: &'a tilemap::RoomCells,
    content: &'a RoomContent,
    enemies: &'a [Hitbox],
) -> Room<'a> {
    RoomWorld {
        cells,
        content,
        enemies,
        answer_touch: unanswered,
    }
}

const fn unanswered(cell: Cell, _: Way) -> Result<bool, MotionRefusal> {
    Err(MotionRefusal::MissingTouchAnswer(cell))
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
        let room = self.room();
        let width = u16::from(self.cells.width());
        let count = self.cells.cells().len();
        let height = u16::try_from(self.cells.height()).unwrap_or(u16::MAX);
        for y in 0..height {
            'cells: for x in 0..width {
                let start = Pair { x, y };
                let Some(mut at) = GridCell::new(x, y) else {
                    continue 'cells;
                };
                for _ in 0..=count {
                    match room.span(Span::one(at))() {
                        Ok(Block::StandsFor(Some(next))) => at = next,
                        Ok(_) | Err(_) => continue 'cells,
                    }
                }
                return Err(WorldFault::StandInLoop(start));
            }
        }
        Ok(())
    }

    #[must_use]
    pub fn room(&self) -> Room<'_> {
        room(&self.cells, &self.content, &self.enemies)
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
    pub fn enemies(&self) -> &[Hitbox] {
        &self.enemies
    }
}

#[cfg(test)]
impl MovementWorld {
    pub(crate) fn one(&self, at: Cell) -> Result<Block, MotionRefusal> {
        let cell = GridCell::new(at.x, at.y).ok_or(MotionRefusal::Outside)?;
        self.room().span(Span::one(cell))()
    }
}

#[cfg(test)]
mod tests;
