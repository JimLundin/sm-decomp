use std::collections::BTreeMap;

use actors::{PopulationEntry, Species};
use camera::{Heights, ViewPosition};
use enum_map::EnumMap;
use render::{ColourOwner, RowColours};
use serde::{Deserialize, Serialize};
use session::progress::{Condition, Version};
use tilemap::{PackedSlopes, Placement, RoomCells, RoomContent, SCREEN_COUNT, SlopeShapes};
use types::{Area, Beam, Cell, DoorwayId, Item, Pair, Position, ScreenKind, Set};

use crate::doors::DoorRule;
use crate::intro_rooms::state::{CollisionGrid, RoomStart};
use crate::loader::request::{NamedStart, RoomId, StartPlace};
use crate::shaft_entry::door::ShaftVersion;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct TilesetId(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct TilePatchId(pub u16);

/// The room's tile colours: the eight sets the background takes.
pub const TILE_COLOUR_SETS: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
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

#[derive(Clone, Debug, PartialEq, Eq)]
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
    pub population: Vec<PopulationEntry>,
    pub setup: VersionSetup,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpeciesRow {
    pub species: Species,
    /// The owner its colours lay over; the set that owner takes is `render`'s.
    pub owner: ColourOwner,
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
    pub colours: [RowColours; TILE_COLOUR_SETS],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HerColours {
    pub beams: Vec<BeamColours>,
    pub suits: SuitColours,
    pub flashing: RowColours,
    pub common: RowColours,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BeamColours {
    pub switched_on: Set<Beam>,
    pub colours: RowColours,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SuitColours {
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
    /// Her beam's colours are those of her beams other than Charge: Charge switched on changes
    /// none of them.
    #[must_use]
    pub fn beam(&self, switched_on: &Set<Beam>) -> Option<&RowColours> {
        let mut charge_aside = *switched_on;
        charge_aside[Beam::Charge] = false;
        self.beams
            .iter()
            .find(|beam| beam.switched_on == charge_aside)
            .map(|beam| &beam.colours)
    }
}

impl SuitColours {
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
