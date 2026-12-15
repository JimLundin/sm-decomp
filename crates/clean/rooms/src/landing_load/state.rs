use std::collections::BTreeSet;

use enum_map::Enum;
use render::Colour;
use render::light::ScreenLight;
use serde::{Deserialize, Serialize};
use types::bounded::Bounded;
use types::{Area, Picture, Set};

use crate::named_start::NamedStart;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoomEntrance {
    CeresShaft,
    LandingSite,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Selection {
    pub area: Area,
    pub entrance: RoomEntrance,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct MapSquare(pub u16);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExploredMap {
    pub explored: BTreeSet<MapSquare>,
    pub available: MapAvailability,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "bool", into = "bool")]
pub enum MapAvailability {
    Unmapped,
    Mapped,
}

impl From<bool> for MapAvailability {
    fn from(value: bool) -> Self {
        if value { Self::Mapped } else { Self::Unmapped }
    }
}

impl From<MapAvailability> for bool {
    fn from(value: MapAvailability) -> Self {
        value == MapAvailability::Mapped
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum UploadContent {
    HudGraphics,
    SpriteGraphics,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum UploadDestination {
    HudPage,
    SpritePage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Bytes(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Upload {
    pub content: UploadContent,
    pub destination: UploadDestination,
    pub length: Bytes,
    pub accepted: Bytes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LoadPhase {
    Pending,
    Sprites(Upload),
    Ready,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColourRow {
    Row0,
    Row1,
    Row2,
    Row3,
    Row4,
    Row5,
    Row6,
    Row7,
}

const COLOUR_ROWS: [ColourRow; 8] = [
    ColourRow::Row0,
    ColourRow::Row1,
    ColourRow::Row2,
    ColourRow::Row3,
    ColourRow::Row4,
    ColourRow::Row5,
    ColourRow::Row6,
    ColourRow::Row7,
];

impl ColourRow {
    #[must_use]
    pub fn new(row: u8) -> Option<Self> {
        COLOUR_ROWS
            .into_iter()
            .find(|candidate| candidate.get() == row)
    }

    #[must_use]
    pub const fn get(self) -> u8 {
        match self {
            Self::Row0 => 0,
            Self::Row1 => 1,
            Self::Row2 => 2,
            Self::Row3 => 3,
            Self::Row4 => 4,
            Self::Row5 => 5,
            Self::Row6 => 6,
            Self::Row7 => 7,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CellPriority {
    Front,
    Behind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapCell {
    pub tile: Picture,
    pub row: ColourRow,
    pub priority: CellPriority,
}

pub const MAP_CELLS: usize = 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Vec<MapCell>", into = "Vec<MapCell>")]
pub struct PreparedMap(Vec<MapCell>);

impl PreparedMap {
    #[must_use]
    pub fn new(cells: Vec<MapCell>) -> Option<Self> {
        if cells.len() == MAP_CELLS {
            Some(Self(cells))
        } else {
            None
        }
    }

    #[must_use]
    pub fn filled(cell: MapCell) -> Self {
        Self(vec![cell; MAP_CELLS])
    }

    #[must_use]
    pub fn cells(&self) -> &[MapCell] {
        &self.0
    }

    pub fn cells_mut(&mut self) -> &mut [MapCell] {
        &mut self.0
    }
}

impl TryFrom<Vec<MapCell>> for PreparedMap {
    type Error = &'static str;

    fn try_from(cells: Vec<MapCell>) -> Result<Self, Self::Error> {
        Self::new(cells).ok_or("a prepared map holds 1,024 cells")
    }
}

impl From<PreparedMap> for Vec<MapCell> {
    fn from(map: PreparedMap) -> Self {
        map.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum Layer {
    Bg1,
    Bg2,
    Bg3,
    Objects,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackgroundMode(pub u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Bg3Placement {
    Usual,
    Front,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TileSize {
    Small,
    Large,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObjectSizes {
    pub small: u8,
    pub large: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Scanning {
    Noninterlaced,
    Interlaced,
}

const LARGEST_BLOCK: u16 = 15;

types::bounded_quantity! {
    pub struct MosaicSize(Bounded<u8, 0, LARGEST_BLOCK>) as u8;
}

impl MosaicSize {
    pub const NONE: Self = Self(Bounded::LOWEST);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mosaic {
    pub size: MosaicSize,
    pub layers: Set<Layer>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "bool", into = "bool")]
pub enum WindowMask {
    Clear,
    Applied,
}

impl From<bool> for WindowMask {
    fn from(value: bool) -> Self {
        if value { Self::Applied } else { Self::Clear }
    }
}

impl From<WindowMask> for bool {
    fn from(value: WindowMask) -> Self {
        value == WindowMask::Applied
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "bool", into = "bool")]
pub enum ColourBlending {
    Off,
    On,
}

impl From<bool> for ColourBlending {
    fn from(value: bool) -> Self {
        if value { Self::On } else { Self::Off }
    }
}

impl From<ColourBlending> for bool {
    fn from(value: ColourBlending) -> Self {
        value == ColourBlending::On
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisplaySettings {
    pub brightness: ScreenLight,
    pub mode: BackgroundMode,
    pub bg3: Bg3Placement,
    pub tiles: TileSize,
    pub object_sizes: ObjectSizes,
    pub primary: Set<Layer>,
    pub secondary: Set<Layer>,
    pub windows: WindowMask,
    pub blending: ColourBlending,
    pub scanning: Scanning,
    pub mosaic: Mosaic,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Display {
    pub live: DisplaySettings,
    pub next: DisplaySettings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Colours {
    pub backdrop: Colour,
    pub queued: Option<Colour>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LandingLoadState {
    pub destination: NamedStart,
    pub phase: LoadPhase,
    pub selection: Selection,
    pub explored: ExploredMap,
    pub finished: Vec<UploadContent>,
    pub first_map: PreparedMap,
    pub second_map: PreparedMap,
    pub display: Display,
    pub colours: Colours,
}
