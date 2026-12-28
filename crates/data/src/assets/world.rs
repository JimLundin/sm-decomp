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
        match choice {
            session::progress::Version::Conditional(index) => {
                self.conditional.get(index).map(|entry| &entry.version)
            }
            session::progress::Version::Default => Some(&self.default),
        }
    }

    #[must_use]
    pub fn version(&self, place: usize) -> Option<&Version> {
        if place == self.conditional.len() {
            self.selected(session::progress::Version::Default)
        } else {
            self.selected(session::progress::Version::Conditional(place))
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

    fn validate_sheets(&self, sheets: &EnemySheets) -> Result<(), Inconsistent> {
        for source in self.enemy_tile_sources() {
            let _ = sheets
                .get(&source)
                .ok_or(Inconsistent::MissingEnemySheet(self.id, source))?;
        }
        Ok(())
    }

    fn validate_footprints(&self) -> Result<(), Inconsistent> {
        let last_version = self.conditional.len();
        let invalid = Inconsistent::DoorFootprint(self.id);
        match self
            .doors
            .iter()
            .flat_map(|door| &door.footprint)
            .find(|cell| cell.version > last_version)
        {
            Some(_) => Err(invalid),
            None => Ok(()),
        }?;
        for version in 0..=last_version {
            let _ = self.level(version).ok_or(invalid)?;
        }
        Ok(())
    }

    #[must_use]
    pub fn level(&self, version: usize) -> Option<Vec<Block>> {
        let source = &self.version(version)?.level;
        if source.iter().any(
            |block| matches!(block.kind, BlockKind::Door(mark) if usize::from(mark.door.0) < self.doors.len()),
        ) {
            None
        } else {
            self.place_doors(source.clone(), version)
        }
    }

    fn place_doors(&self, mut level: Vec<Block>, version: usize) -> Option<Vec<Block>> {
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

const fn room_id(room: &Room) -> RoomId {
    room.id
}

const fn doorway_id(doorway: &Doorway) -> DoorwayId {
    doorway.id
}

fn repeated<T, K: Copy + PartialEq>(items: &[T], key: impl Fn(&T) -> K) -> Option<K> {
    items
        .iter()
        .map(&key)
        .enumerate()
        .find(|&(seen, id)| items.iter().take(seen).map(&key).any(|other| other == id))
        .map(|(_, id)| id)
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
        match repeated(rooms, room_id) {
            Some(id) => Err(Inconsistent::RepeatedRoom(id)),
            None => Ok(()),
        }?;
        match repeated(doorways, doorway_id) {
            Some(id) => Err(Inconsistent::RepeatedDoorway(id)),
            None => Ok(()),
        }?;
        for room in rooms {
            let _ = u16::try_from(room.doors.len().saturating_sub(1))
                .map_err(|_| Inconsistent::DoorCapacity(room.id))?;
        }
        for room in rooms {
            self.validate_doorways(room)?;
        }
        for room in rooms {
            room.validate_footprints()?;
        }
        for room in rooms {
            room.validate_sheets(enemy_sheets)?;
        }
        Ok(())
    }

    fn validate_doorways(&self, room: &Room) -> Result<(), Inconsistent> {
        let entrances = room.doors.iter().filter_map(|door| match door.exit {
            Door::To(id) => Some(id),
            Door::Nowhere => None,
        });
        for id in entrances {
            let _ = self
                .doorway(id)
                .ok_or(Inconsistent::MissingDoorway(room.id))?;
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
