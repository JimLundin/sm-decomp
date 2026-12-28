use std::collections::BTreeMap;

use actors::{PopulationEntry, Species};
use camera::{Heights, ViewPosition};
use enum_map::{Enum, EnumMap};
use render::{ColourOwner, SeenColours, TileColours};
use serde::{Deserialize, Serialize};
use session::progress::{Condition, Version};
use tilemap::{PackedSlopes, Placement, RoomCells, RoomContent, ScreensAtStart, SlopeShapes};
use types::suit::Suit;
use types::{Area, Beam, Cell, DoorwayId, Membership, Pair, Position, Set};

use crate::doors::{DoorRule, ItemVisibility, RoomMusic};
use crate::intro_rooms::state::{CollisionGrid, RoomStart};
use crate::loader::request::{RoomId, StartPlace};
use crate::shaft_entry::door::ShaftVersion;
use types::NamedStart;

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
    pub map_place: Pair<i32>,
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
pub enum HazePlacement {
    None,
    Ceres,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Tileset {
    pub colours: TileColours,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct HerColours {
    pub beams: BeamPalettes,
    #[serde(with = "types::suit::rows")]
    pub suits: EnumMap<Suit, SeenColours>,
    pub flashing: SeenColours,
    pub common: SeenColours,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct BeamColours {
    pub switched_on: Set<Beam>,
    pub colours: SeenColours,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DuplicateBeamPalette(pub Set<Beam>);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum)]
struct BeamPaletteKey {
    wave: Membership,
    ice: Membership,
    spazer: Membership,
    plasma: Membership,
}

impl From<&Set<Beam>> for BeamPaletteKey {
    fn from(beams: &Set<Beam>) -> Self {
        Self {
            wave: beams.membership(Beam::Wave),
            ice: beams.membership(Beam::Ice),
            spazer: beams.membership(Beam::Spazer),
            plasma: beams.membership(Beam::Plasma),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct BeamPalettes {
    rows: Vec<BeamColours>,
    #[serde(skip)]
    by_beam: EnumMap<BeamPaletteKey, Option<usize>>,
}

impl BeamPalettes {
    pub fn new(rows: impl IntoIterator<Item = BeamColours>) -> Result<Self, DuplicateBeamPalette> {
        let mut palettes = Self::default();
        for row in rows {
            palettes.insert(row)?;
        }
        Ok(palettes)
    }

    pub fn insert(&mut self, mut row: BeamColours) -> Result<(), DuplicateBeamPalette> {
        row.switched_on.remove(Beam::Charge);
        let entry = &mut self.by_beam[BeamPaletteKey::from(&row.switched_on)];
        match entry {
            Some(_) => Err(DuplicateBeamPalette(row.switched_on)),
            None => {
                let _ = entry.insert(self.rows.len());
                self.rows.push(row);
                Ok(())
            }
        }
    }

    pub fn colours_mut(&mut self) -> impl Iterator<Item = &mut SeenColours> {
        self.rows.iter_mut().map(|row| &mut row.colours)
    }

    fn get(&self, switched_on: BeamPaletteKey) -> Option<&SeenColours> {
        let index = self.by_beam[switched_on]?;
        self.rows.get(index).map(|row| &row.colours)
    }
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
            Version::Conditional(index) => self.versions.get(index).map(|choice| &choice.plan),
            Version::Default => Some(&self.usual),
        }
    }

    #[must_use]
    pub fn start_place(&self, StartPlace(place): StartPlace) -> Option<&StartPlacePlan> {
        self.start_places.get(usize::from(place))
    }
}

impl HerColours {
    #[must_use]
    pub fn beam(&self, switched_on: &Set<Beam>) -> Option<&SeenColours> {
        self.beams.get(BeamPaletteKey::from(switched_on))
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
