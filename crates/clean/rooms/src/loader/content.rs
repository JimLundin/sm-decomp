use std::collections::BTreeMap;

use actors::{ActorFamily, Species};
use camera::{Heights, ViewPosition};
use enum_map::EnumMap;
use render::{RowColours, SpriteRow};
use session::progress::{Condition, Version};
use tilemap::{PackedSlopes, Placement, RoomCells, RoomContent, SCREEN_COUNT, SlopeShapes};
use types::{Area, Beam, Cell, DoorwayId, Item, Pair, Position, Px, ScreenKind, Set};

use crate::doors::DoorRule;
use crate::intro_rooms::state::{CollisionGrid, RoomStart};
use crate::loader::request::{NamedStart, RoomId, StartPlace};
use crate::shaft_entry::door::ShaftVersion;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TilesetId(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TilePatchId(pub u16);

pub const BACKGROUND_ROWS: usize = 8;

#[derive(Clone, Debug)]
pub struct LoaderContent {
    pub rooms: BTreeMap<RoomId, RoomPlan>,
    pub doorways: BTreeMap<DoorwayId, DoorwayPlan>,
    pub named_starts: EnumMap<NamedStart, Option<NamedPlace>>,
    pub tilesets: BTreeMap<TilesetId, Tileset>,
    pub species: BTreeMap<Species, RowColours>,
    pub her: HerColours,
    pub slope_shapes: SlopeShapes,
    pub flashbacks: FlashbackRooms,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NamedPlace {
    pub room: RoomId,
    pub place: StartPlace,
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
    pub size: Pair<u8>,
    pub heights: Heights,
    pub versions: Vec<ConditionalVersion>,
    pub usual: VersionPlan,
    pub start_places: Vec<StartPlacePlan>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StartPlacePlan {
    pub doorway: Option<DoorwayId>,
    pub her: Position,
    pub view: ViewPosition,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConditionalVersion {
    pub condition: Condition,
    pub plan: VersionPlan,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VersionScreens {
    Table([ScreenKind; SCREEN_COUNT]),
    Own(Vec<ScreenKind>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Resident {
    pub family: ActorFamily,
    pub place: Pair<Px>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VersionPlan {
    pub cells: RoomCells,
    pub slopes: PackedSlopes,
    pub blocks: RoomContent,
    pub screens: VersionScreens,
    pub placements: Vec<Placement>,
    pub tileset: TilesetId,
    pub patches: Vec<TilePatchId>,
    pub species: Vec<SpeciesRow>,
    pub population: Vec<Resident>,
    pub setup: VersionSetup,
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

    #[must_use]
    pub fn start_place(&self, place: StartPlace) -> Option<&StartPlacePlan> {
        self.start_places.get(usize::from(place.0))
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
