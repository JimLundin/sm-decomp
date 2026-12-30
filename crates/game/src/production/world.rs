#[cfg(test)]
use tilemap::MotionRefusal;
use tilemap::{RoomContent, RoomWorld};
use types::{Block, Cell, GridCell, Hitbox, Span, World};

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum WorldFault {
    #[error("a stand-in chain of the saved world loops")]
    StandInLoop(Cell),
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
            .filter_map(|placed| GridCell::try_from(placed.at).ok());
        if let Some(start) = cells.find(|&at| {
            (0..=count)
                .try_fold(at, |reached, _| stands_for(&room, reached))
                .is_some()
        }) {
            return Err(WorldFault::StandInLoop(start.into()));
        }
        Ok(())
    }

    #[must_use]
    pub fn room(&self) -> RoomWorld<'_> {
        RoomWorld {
            cells: &self.cells,
            content: &self.content,
            enemies: &self.enemies,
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
        self.room()
            .span_cell(Span::one(cell), 0)
            .map(|answer| answer.block)
    }
}

fn stands_for(room: &RoomWorld<'_>, at: GridCell) -> Option<GridCell> {
    match room.span_cell(Span::one(at), 0) {
        Ok(types::SpanCell {
            block: Block::StandsFor(Some(next)),
            ..
        }) => Some(next),
        Ok(_) | Err(_) => None,
    }
}

#[cfg(test)]
mod tests;
