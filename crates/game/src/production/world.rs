#[cfg(test)]
use tilemap::MotionRefusal;
use tilemap::{RoomContent, RoomWorld};
use types::{Block, Cell, GridCell, Hitbox, Span, World};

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

impl core::fmt::Display for WorldFault {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let Self::StandInLoop(_) = self;
        f.write_str("a stand-in chain of the saved world loops")
    }
}

pub struct Geometry {
    pub cells: tilemap::RoomCells,
    pub enemies: Vec<Hitbox>,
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
    type Error = WorldFault;

    fn try_from(saved: SavedWorld) -> Result<Self, Self::Error> {
        Self::new(saved.cells, saved.content, saved.enemies)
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
        let count = self.cells.cells().len();
        let mut cells = self
            .cells
            .iter_cells()
            .into_iter()
            .filter_map(|(cell, _)| GridCell::try_from(cell).ok());
        let next = |at, _| match room.span(Span::one(at))() {
            Ok(types::SpanCell {
                block: Block::StandsFor(Some(next)),
                ..
            }) => Some(next),
            Ok(_) | Err(_) => None,
        };
        if let Some(start) = cells.find(|&at| (0..=count).try_fold(at, next).is_some()) {
            return Err(WorldFault::StandInLoop(start.into()));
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
    pub fn into_geometry(self) -> Geometry {
        Geometry {
            cells: self.cells,
            enemies: self.enemies,
        }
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
