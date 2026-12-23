pub mod doorways;
pub mod rooms;

pub use ::actors::vent::VentMount;
pub use ::actors::vent::puff::VentFacing;
pub use ::actors::{ActorFamily, PopulationEntry, Species};
pub use ::rooms::doors::DoorRule;
use ::rooms::doors::EscapeRoute;
use ::rooms::loader::{RoomId, TilesetId};
pub use types::{BossKind, Event, Fixed, Heading, Item, Pair, Px, Set, Side};

use crate::assets::actors::{
    DoorEnemyTiles, EnemyGraphics, EnemySheets, EnemyTilePatch, EnemyTileSource,
};
use crate::level::{Block, BlockKind, ScrollArea};
use crate::plm::PlmPopulation;
use crate::room::{Area, Screens, Scrollers};
use types::DoorwayId;
use types::room_cell::{DoorMark, DoorPlace, RoomMarkFlag};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Door {
    To(DoorwayId),
    Nowhere,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PlacedDoor {
    pub exit: Door,
    pub footprint: Vec<DoorCellPlacement>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DoorCellPlacement {
    pub version: usize,
    pub cell: types::Cell,
    pub flag: RoomMarkFlag,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Doorway {
    pub id: DoorwayId,
    pub room: RoomId,
    pub arrival: Arrival,
    pub rule: DoorRule,
}

impl Doorway {
    #[must_use]
    pub fn escape_route(&self) -> EscapeRoute {
        if self.id == doorways::FALLING_TILE_TO_ELEVATOR {
            EscapeRoute::FallingTilesToElevator
        } else {
            EscapeRoute::Elsewhere
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum RoomSetup {
    CeresHaze,
    CeresHazeDoorShut { top: [u16; 2] },
    CeresRidleyHaze,
    Nothing,
}

impl RoomSetup {
    #[must_use]
    pub const fn closing_anchor(self) -> Option<[u16; 2]> {
        match self {
            Self::CeresHazeDoorShut { top } => Some(top),
            Self::CeresHaze | Self::CeresRidleyHaze | Self::Nothing => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ScreenCoordinate(pub u8);

impl ScreenCoordinate {
    #[must_use]
    pub fn pixels(self) -> Px {
        core::num::Wrapping(u16::from(self.0) << 8)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Arrival {
    pub way: Heading,
    pub view: Pair<ScreenCoordinate>,
    pub speed: Option<Fixed>,
    pub spawn: Option<types::Position>,
}

pub use session::progress::Condition;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct MapPlace {
    pub area: Area,
    pub x: u8,
    pub y: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Back {
    Level,
    Background,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Version {
    pub music: ::rooms::doors::RoomMusic,
    pub level: Vec<Block>,
    pub scrolls: Vec<ScrollArea>,
    pub tileset: TilesetId,
    pub back: Back,
    pub plms: PlmPopulation,
    pub enemies: Vec<EnemyGraphics>,
    pub starting_enemy_tiles: Vec<EnemyTilePatch>,
    pub door_enemy_tiles: Vec<DoorEnemyTiles>,
    pub population: Vec<PopulationEntry>,
    pub setup: RoomSetup,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Conditional {
    pub condition: Condition,
    pub version: Version,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ItemLighting {
    Lit,
    Dark,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Room {
    pub id: RoomId,
    pub place: MapPlace,
    pub size: Screens,
    pub scrollers: Scrollers,
    pub item_lighting: ItemLighting,
    pub doors: Vec<PlacedDoor>,
    pub conditional: Vec<Conditional>,
    pub default: Version,
}

impl Room {
    #[must_use]
    pub fn selected(&self, choice: session::progress::Version) -> Option<&Version> {
        let place = match choice {
            session::progress::Version::Conditional(index) => index,
            session::progress::Version::Default => self.conditional.len(),
        };
        self.version(place)
    }

    #[must_use]
    pub fn version(&self, place: usize) -> Option<&Version> {
        if place == self.conditional.len() {
            Some(&self.default)
        } else {
            self.conditional.get(place).map(|entry| &entry.version)
        }
    }

    fn enemy_tile_sources(&self) -> impl Iterator<Item = EnemyTileSource> {
        self.conditional
            .iter()
            .map(|entry| &entry.version)
            .chain(std::iter::once(&self.default))
            .flat_map(|version| {
                version
                    .starting_enemy_tiles
                    .iter()
                    .map(|patch| patch.source)
                    .chain(version.door_enemy_tiles.iter().map(|patch| patch.source))
            })
    }

    #[must_use]
    pub fn level(&self, version: usize) -> Option<Vec<Block>> {
        let mut level = self.version(version)?.level.clone();
        if level.iter().any(
            |block| matches!(block.kind, BlockKind::Door(mark) if usize::from(mark.door.0) < self.doors.len()),
        ) {
            return None;
        }
        let width = usize::from(self.size.blocks_across());
        let blocks = self.size.blocks();
        let footprint = self
            .doors
            .iter()
            .enumerate()
            .flat_map(|(place, door)| door.footprint.iter().map(move |cell| (place, cell)));
        for (place, placement) in footprint.filter(|(_, cell)| cell.version == version) {
            let x = usize::from(placement.cell.x);
            let y = usize::from(placement.cell.y);
            let index = y
                .checked_mul(width)?
                .checked_add(x)
                .filter(|&index| x < width && index < blocks)?;
            let block = level
                .get_mut(index)
                .filter(|block| !matches!(block.kind, BlockKind::Door(_)))?;
            block.kind = BlockKind::Door(DoorMark {
                door: DoorPlace(u16::try_from(place).ok()?),
                flag: placement.flag,
            });
        }
        Some(level)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct World {
    rooms: Vec<Room>,
    doorways: Vec<Doorway>,
    enemy_sheets: EnemySheets,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Inconsistent {
    RepeatedRoom(RoomId),
    RepeatedDoorway(DoorwayId),
    MissingDoorway(RoomId),
    DoorFootprint(RoomId),
    DoorCapacity(RoomId),
    MissingEnemySheet(RoomId, EnemyTileSource),
}

fn repeated<T, K: Copy + Ord>(items: &[T], key: impl Fn(&T) -> K) -> Option<K> {
    let mut seen = std::collections::BTreeSet::new();
    items.iter().map(key).find(|id| !seen.insert(*id))
}

impl World {
    pub fn new(rooms: Vec<Room>, doorways: Vec<Doorway>) -> Result<Self, Inconsistent> {
        Self::with_enemy_sheets(rooms, doorways, EnemySheets::new())
    }

    pub fn with_enemy_sheets(
        rooms: Vec<Room>,
        doorways: Vec<Doorway>,
        enemy_sheets: EnemySheets,
    ) -> Result<Self, Inconsistent> {
        let world = Self {
            rooms,
            doorways,
            enemy_sheets,
        };
        world.validate()?;
        Ok(world)
    }

    pub(crate) fn validate(&self) -> Result<(), Inconsistent> {
        let Self {
            rooms,
            doorways,
            enemy_sheets,
        } = self;
        if let Some(id) = repeated(rooms, |room| room.id) {
            return Err(Inconsistent::RepeatedRoom(id));
        }
        if let Some(id) = repeated(doorways, |doorway| doorway.id) {
            return Err(Inconsistent::RepeatedDoorway(id));
        }
        if let Some(room) = rooms
            .iter()
            .find(|room| u16::try_from(room.doors.len().saturating_sub(1)).is_err())
        {
            return Err(Inconsistent::DoorCapacity(room.id));
        }
        let held = |id: DoorwayId| doorways.iter().any(|doorway| doorway.id == id);
        let missing = rooms.iter().find(|room| {
            room.doors
                .iter()
                .any(|door| matches!(door.exit, Door::To(id) if !held(id)))
        });
        if let Some(room) = missing {
            return Err(Inconsistent::MissingDoorway(room.id));
        }
        if let Some(room) = rooms.iter().find(|room| {
            room.doors
                .iter()
                .flat_map(|door| &door.footprint)
                .any(|cell| cell.version > room.conditional.len())
                || (0..=room.conditional.len()).any(|version| room.level(version).is_none())
        }) {
            return Err(Inconsistent::DoorFootprint(room.id));
        }
        let missing_sheet = rooms.iter().find_map(|room| {
            let source = room
                .enemy_tile_sources()
                .find(|source| !enemy_sheets.contains_key(source))?;
            Some(Inconsistent::MissingEnemySheet(room.id, source))
        });
        if let Some(error) = missing_sheet {
            return Err(error);
        }
        Ok(())
    }

    #[must_use]
    pub const fn enemy_sheets(&self) -> &EnemySheets {
        &self.enemy_sheets
    }

    #[must_use]
    pub fn doorway(&self, id: DoorwayId) -> Option<&Doorway> {
        self.doorways.iter().find(|doorway| doorway.id == id)
    }

    #[must_use]
    pub fn leads_to(&self, door: Door) -> Option<RoomId> {
        match door {
            Door::To(id) => self.doorway(id).map(|doorway| doorway.room),
            Door::Nowhere => None,
        }
    }

    #[must_use]
    pub fn room(&self, id: RoomId) -> Option<&Room> {
        self.rooms.iter().find(|room| room.id == id)
    }

    pub fn rooms(&self) -> impl Iterator<Item = &Room> {
        self.rooms.iter()
    }

    pub fn doorways(&self) -> impl Iterator<Item = &Doorway> {
        self.doorways.iter()
    }
}

#[cfg(test)]
mod tests;
