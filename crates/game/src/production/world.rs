#[cfg(test)]
use tilemap::MotionRefusal;
use tilemap::{RoomContent, RoomWorld};
use types::{Block, Cell, GridCell, Hitbox, Pair, Span, World};

pub type Room<'a> = RoomWorld<'a>;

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
    }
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
        let mut cells = (0..height).flat_map(|y| {
            (0..width).filter_map(move |x| Some((Pair { x, y }, GridCell::new(x, y)?)))
        });
        let next = |at, _| match room.span(Span::one(at))() {
            Ok(types::SpanCell {
                block: Block::StandsFor(Some(next)),
                ..
            }) => Some(next),
            Ok(_) | Err(_) => None,
        };
        if let Some((start, _)) = cells.find(|&(_, at)| (0..=count).try_fold(at, next).is_some()) {
            return Err(WorldFault::StandInLoop(start));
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

    #[must_use]
    pub fn into_geometry(self) -> (tilemap::RoomCells, Vec<Hitbox>) {
        (self.cells, self.enemies)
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
        self.room().span(Span::one(cell))().map(|answer| answer.block)
    }
}

#[cfg(test)]
mod tests;
