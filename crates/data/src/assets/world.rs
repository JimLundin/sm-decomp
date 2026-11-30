pub mod doorways;
pub mod rooms;

pub use types::{BossKind, Event, Fixed, Heading, Item, Pair, Px, Set, Side};

use crate::assets::actors::{DoorEnemyTiles, EnemyGraphics, EnemyTilePatch};
use crate::id::{DoorwayId, RoomId, TilesetId};
use crate::level::{Block, BlockKind, DoorIndex, ScrollArea};
use crate::plm::PlmPopulation;
use crate::room::{Area, Screens, Scrollers};

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Door {
    To(DoorwayId),
    Nowhere,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct PlacedDoor {
    pub exit: Door,
    pub footprint: Vec<DoorCellPlacement>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct DoorCellPlacement {
    pub version: usize,
    pub cell: types::Cell,
    pub flag: bool,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Doorway {
    pub id: DoorwayId,
    pub room: RoomId,
    pub arrival: Arrival,
    pub rule: DoorRule,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoorRule {
    FromCeresElevatorShaft,
    Nothing,
    ToCeresElevatorShaft,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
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

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenCoordinate(pub u8);

impl ScreenCoordinate {
    #[must_use]
    pub fn pixels(self) -> Px {
        core::num::Wrapping(u16::from(self.0) << 8)
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Arrival {
    pub way: Heading,
    pub view: Pair<ScreenCoordinate>,
    pub speed: Option<Fixed>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Condition {
    EnteredBy(DoorwayId),
    Happened(Event),
    Defeated(Set<BossKind>),
    Has(Item),
    MorphBallAndMissiles,
    PowerBombs,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MapPlace {
    pub area: Area,
    pub x: u8,
    pub y: u8,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Back {
    Level,
    Background,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Version {
    pub level: Vec<Block>,
    pub scrolls: Vec<ScrollArea>,
    pub tileset: TilesetId,
    pub back: Back,
    pub plms: PlmPopulation,
    pub enemies: Vec<EnemyGraphics>,
    pub starting_enemy_tiles: Vec<EnemyTilePatch>,
    pub door_enemy_tiles: Vec<DoorEnemyTiles>,
    pub ceres_doors: Vec<CeresDoorPlacement>,
    pub ceres_ridley: bool,
    pub ceres_vents: Vec<CeresVentPlacement>,
    pub setup: RoomSetup,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct CeresVentPlacement {
    pub slot: usize,
    pub facing: CeresVentFacing,
    pub position: Pair<Px>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum CeresVentFacing {
    Up,
    Left,
    Down,
    Right,
    ShaftLeft,
    ShaftRight,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct CeresDoorPlacement {
    pub slot: usize,
    pub kind: CeresDoorKind,
    pub position: Pair<Px>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum CeresDoorKind {
    Door(Side),
    GetawayWall(Side),
    RidleyDoor,
    ShaftDoor,
    ShaftOverlay,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Conditional {
    pub condition: Condition,
    pub version: Version,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemLighting {
    Lit,
    Dark,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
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
    pub fn version(&self, place: usize) -> Option<&Version> {
        self.conditional
            .get(place)
            .map(|entry| &entry.version)
            .or_else(|| (place == self.conditional.len()).then_some(&self.default))
    }

    #[must_use]
    pub fn level(&self, version: usize) -> Option<Vec<Block>> {
        let mut level = self.version(version)?.level.clone();
        if level.iter().any(
            |block| matches!(block.kind, BlockKind::Door(mark) if mark.place() < self.doors.len()),
        ) {
            return None;
        }
        let width = usize::from(self.size.blocks_across());
        let blocks = self.size.blocks();
        for (place, door) in self.doors.iter().enumerate() {
            for placement in door.footprint.iter().filter(|cell| cell.version == version) {
                let x = usize::from(placement.cell.x);
                let y = usize::from(placement.cell.y);
                if x >= width {
                    return None;
                }
                let index = y.checked_mul(width)?.checked_add(x)?;
                if index >= blocks {
                    return None;
                }
                let block = level.get_mut(index)?;
                if matches!(block.kind, BlockKind::Door(_)) {
                    return None;
                }
                block.kind = BlockKind::Door(DoorIndex::from_place(place, placement.flag)?);
            }
        }
        Some(level)
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct World {
    rooms: Vec<Room>,
    doorways: Vec<Doorway>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Inconsistent {
    RepeatedRoom(RoomId),
    RepeatedDoorway(DoorwayId),
    MissingDoorway(RoomId),
    DoorFootprint(RoomId),
}

fn repeated<T, K: PartialEq>(items: &[T], key: impl Fn(&T) -> K) -> Option<K> {
    items.iter().enumerate().find_map(|(place, item)| {
        let own = key(item);
        items
            .iter()
            .take(place)
            .any(|earlier| key(earlier) == own)
            .then_some(own)
    })
}

impl World {
    pub fn new(rooms: Vec<Room>, doorways: Vec<Doorway>) -> Result<Self, Inconsistent> {
        if let Some(id) = repeated(&rooms, |room| room.id) {
            return Err(Inconsistent::RepeatedRoom(id));
        }
        if let Some(id) = repeated(&doorways, |doorway| doorway.id) {
            return Err(Inconsistent::RepeatedDoorway(id));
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
        Ok(Self { rooms, doorways })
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
}

#[cfg(test)]
mod tests;
