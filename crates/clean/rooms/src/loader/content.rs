use std::collections::BTreeMap;

use actors::{PopulationEntry, Species};
use camera::{Heights, ViewPosition};
use enum_map::EnumMap;
use render::{ColourOwner, SeenColours, TileColours};
use serde::{Deserialize, Serialize};
use session::progress::{Condition, Version};
use tilemap::{PackedSlopes, Placement, RoomCells, RoomContent, ScreensAtStart, SlopeShapes};
use types::{Area, Beam, Cell, DoorwayId, Item, Pair, Position, Set};

use crate::doors::{DoorRule, ItemVisibility, RoomMusic};
use crate::intro_rooms::state::{CollisionGrid, RoomStart};
use crate::loader::request::{RoomId, StartPlace};
use crate::named_start::NamedStart;
use crate::shaft_entry::door::ShaftVersion;

#[derive(
    Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash,
)]
pub struct TilesetId(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct TilePatchId(pub u16);

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct LoaderPlans {
    pub rooms: BTreeMap<RoomId, RoomPlan>,
    pub doorways: BTreeMap<DoorwayId, DoorwayPlan>,
    pub named_starts: EnumMap<NamedStart, Option<NamedPlace>>,
    pub tilesets: BTreeMap<TilesetId, Tileset>,
    pub species: BTreeMap<Species, SeenColours>,
    pub her: HerColours,
    pub slope_shapes: SlopeShapes,
    pub flashbacks: FlashbackRooms,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct NamedPlace {
    pub room: RoomId,
    pub place: StartPlace,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct DoorwayPlan {
    pub room: RoomId,
    pub rule: DoorRule,
    pub items_dark: ItemVisibility,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct RoomPlan {
    pub area: Area,
    pub map_place: hud::Place,
    pub size: Pair<u8>,
    pub heights: Heights,
    pub versions: Vec<ConditionalVersion>,
    pub usual: VersionPlan,
    pub start_places: Vec<StartPlacePlan>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct StartPlacePlan {
    pub doorway: Option<DoorwayId>,
    pub her: Position,
    pub view: ViewPosition,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct ConditionalVersion {
    pub condition: Condition,
    pub plan: VersionPlan,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct VersionPlan {
    pub cells: RoomCells,
    pub slopes: PackedSlopes,
    pub blocks: RoomContent,
    pub screens: ScreensAtStart,
    pub placements: Vec<Placement>,
    pub tileset: TilesetId,
    pub patches: Vec<TilePatchId>,
    pub species: Vec<SpeciesRow>,
    pub population: Vec<PopulationEntry>,
    pub setup: VersionSetup,
    pub haze: HazePlacement,
    pub music: RoomMusic,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct SpeciesRow {
    pub species: Species,
    pub owner: ColourOwner,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum VersionSetup {
    Nothing,
    Shaft {
        version: ShaftVersion,
        door_top: Cell,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(from = "bool")]
pub enum HazePlacement {
    None,
    Place,
}

impl From<bool> for HazePlacement {
    fn from(places_haze: bool) -> Self {
        if places_haze { Self::Place } else { Self::None }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Tileset {
    pub colours: TileColours,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct HerColours {
    pub beams: Vec<BeamColours>,
    pub suits: EachSuitColours,
    pub flashing: SeenColours,
    pub common: SeenColours,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct BeamColours {
    pub switched_on: Set<Beam>,
    pub colours: SeenColours,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct EachSuitColours {
    pub power: SeenColours,
    pub varia: SeenColours,
    pub gravity: SeenColours,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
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

impl BeamColours {
    #[must_use]
    pub fn palette_key(mut switched_on: Set<Beam>) -> Set<Beam> {
        switched_on[Beam::Charge] = false;
        switched_on
    }
}

impl HerColours {
    #[must_use]
    pub fn beam(&self, switched_on: &Set<Beam>) -> Option<&SeenColours> {
        let key = BeamColours::palette_key(*switched_on);
        self.beams
            .iter()
            .find(|beam| beam.switched_on == key)
            .map(|beam| &beam.colours)
    }
}

impl EachSuitColours {
    #[must_use]
    pub fn worn(&self, switched_on: &Set<Item>) -> &SeenColours {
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
