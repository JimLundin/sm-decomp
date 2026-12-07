use std::collections::BTreeMap;

use camera::Heights;
use render::RowColours;
use session::progress::{Condition, Version};
use tilemap::{Placement, RoomCells, RoomContent, ScreensAtStart, ScreensSize, SlopeShapes};
use types::room_cell::ShapeNumber;
use types::{Area, Beam, Cell, DoorwayId, Flip, Item, Set};

use crate::doors::DoorRule;
use crate::intro_rooms::state::{CollisionGrid, RoomStart};
use crate::loader::actors::{ActorPlacement, Species};
use crate::loader::colours::{BACKGROUND_ROWS, SpriteRow};
use crate::loader::request::RoomId;
use crate::shaft_entry::door::ShaftVersion;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TilesetId(pub u16);

#[derive(Clone, Debug)]
pub struct LoaderContent {
    pub rooms: BTreeMap<RoomId, RoomPlan>,
    pub doorways: BTreeMap<DoorwayId, DoorwayPlan>,
    pub tilesets: BTreeMap<TilesetId, Tileset>,
    pub species: BTreeMap<Species, RowColours>,
    pub her: HerColours,
    pub slope_shapes: SlopeShapes,
    pub flashbacks: FlashbackRooms,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DoorwayPlan {
    pub room: RoomId,
    pub rule: DoorRule,
    pub items_dark: bool,
}

#[derive(Clone, Debug)]
pub struct RoomPlan {
    pub area: Area,
    pub map_place: hud::Place,
    pub size: ScreensSize,
    pub heights: Heights,
    pub versions: Vec<ConditionalVersion>,
    pub usual: VersionPlan,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConditionalVersion {
    pub condition: Condition,
    pub plan: VersionPlan,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VersionPlan {
    pub cells: RoomCells,
    pub terrain: Vec<TerrainCell>,
    pub blocks: RoomContent,
    pub screens: ScreensAtStart,
    pub placements: Vec<Placement>,
    pub tileset: TilesetId,
    pub species: Vec<SpeciesRow>,
    pub actors: Vec<ActorPlacement>,
    pub setup: VersionSetup,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TerrainCell {
    pub at: Cell,
    pub shape: ShapeNumber,
    pub flip: Flip,
    pub flag: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpeciesRow {
    pub species: Species,
    pub row: SpriteRow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VersionSetup {
    Nothing,
    Shaft {
        version: ShaftVersion,
        door_top: Cell,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tileset {
    pub rows: [RowColours; BACKGROUND_ROWS],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HerColours {
    pub beams: Vec<BeamColours>,
    pub suits: SuitRows,
    pub flashing: RowColours,
    pub common: RowColours,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BeamColours {
    pub switched_on: Set<Beam>,
    pub row: RowColours,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SuitRows {
    pub power: RowColours,
    pub varia: RowColours,
    pub gravity: RowColours,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlashbackRooms {
    pub fight: CollisionGrid,
    pub discovery: CollisionGrid,
}

impl RoomPlan {
    #[must_use]
    pub fn version(&self, version: Version) -> Option<&VersionPlan> {
        match version {
            Version::Conditional(index) => self.versions.get(index).map(|version| &version.plan),
            Version::Default => Some(&self.usual),
        }
    }
}

impl HerColours {
    #[must_use]
    pub fn beam(&self, switched_on: &Set<Beam>) -> Option<&RowColours> {
        self.beams
            .iter()
            .find(|beam| beam.switched_on == *switched_on)
            .map(|beam| &beam.row)
    }
}

impl SuitRows {
    #[must_use]
    pub fn worn(&self, switched_on: &Set<Item>) -> &RowColours {
        if switched_on[Item::GravitySuit] {
            &self.gravity
        } else if switched_on[Item::VariaSuit] {
            &self.varia
        } else {
            &self.power
        }
    }
}

impl FlashbackRooms {
    #[must_use]
    pub const fn of(&self, start: RoomStart) -> &CollisionGrid {
        match start {
            RoomStart::Fight => &self.fight,
            RoomStart::Discovery => &self.discovery,
        }
    }
}
