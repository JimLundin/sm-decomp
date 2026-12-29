use std::collections::BTreeSet;

use enum_map::Enum;
use render::Colour;
use render::light::ScreenLight;
use serde::{Deserialize, Serialize};
use types::bounded::Bounded;
use types::{Area, Picture, Set};

use types::NamedStart;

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
pub enum MapAvailability {
    Unmapped,
    Mapped,
}

impl MapAvailability {
    #[must_use]
    pub const fn of(status: session::progress::MapStatus) -> Self {
        if status.is_known() {
            Self::Mapped
        } else {
            Self::Unmapped
        }
    }

    #[must_use]
    pub fn collected(maps: &Set<Area>, area: Area) -> Self {
        if maps.contains(area) {
            Self::Mapped
        } else {
            Self::Unmapped
        }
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

impl Bytes {
    const fn is_within(self, Self(length): Self) -> bool {
        self.0 <= length
    }

    const fn is_same_count(self, Self(count): Self) -> bool {
        self.0 == count
    }

    fn checked_add(self, Self(more): Self) -> Option<Self> {
        self.0.checked_add(more).map(Self)
    }
}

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
    Sprites(SpriteProgress),
    Ready,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct SpriteProgress {
    length: Bytes,
    accepted: Bytes,
}

impl SpriteProgress {
    #[must_use]
    pub const fn new(length: Bytes, accepted: Bytes) -> Option<Self> {
        if accepted.is_within(length) {
            Some(Self { length, accepted })
        } else {
            None
        }
    }

    #[must_use]
    pub const fn upload(self) -> Upload {
        Upload {
            content: UploadContent::SpriteGraphics,
            destination: UploadDestination::SpritePage,
            length: self.length,
            accepted: self.accepted,
        }
    }

    pub(super) const fn started(length: Bytes) -> Self {
        Self {
            length,
            accepted: Bytes(0),
        }
    }

    pub(super) fn accepting(self, bytes: Bytes) -> Option<Self> {
        Self::new(self.length, self.accepted.checked_add(bytes)?)
    }

    pub(super) const fn is_fully_accepted(self) -> bool {
        self.accepted.is_same_count(self.length)
    }
}

impl<'de> Deserialize<'de> for SpriteProgress {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Progress {
            length: Bytes,
            accepted: Bytes,
        }

        let Progress { length, accepted } = Progress::deserialize(deserializer)?;
        match Self::new(length, accepted) {
            Some(progress) => Ok(progress),
            None => Err(serde::de::Error::custom(
                "accepted sprite bytes exceed the upload length",
            )),
        }
    }
}

types::bounded_quantity! {
    pub struct ColourRow(Bounded<u8, 0, 7>) as u8;
}

const TOP_BAND_ROW: u16 = 3;

impl ColourRow {
    pub(super) const FIRST: Self = Self(Bounded::LOWEST);
    pub(super) const TOP_BAND: Self = Self(Bounded::constant::<TOP_BAND_ROW>());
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
#[serde(try_from = "Vec<MapCell>")]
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
        Self(std::iter::repeat_n(cell, MAP_CELLS).collect())
    }

    #[must_use]
    pub fn cells(&self) -> &[MapCell] {
        &self.0
    }

    pub(crate) fn overlaid(&self, leading: Vec<MapCell>) -> Self {
        let rest = self.0.iter().copied().skip(leading.len());
        Self(leading.into_iter().chain(rest).take(self.0.len()).collect())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreparedMapError {
    WrongCellCount,
}

impl std::fmt::Display for PreparedMapError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::WrongCellCount => formatter.write_str("a prepared map holds 1,024 cells"),
        }
    }
}

impl TryFrom<Vec<MapCell>> for PreparedMap {
    type Error = PreparedMapError;

    fn try_from(cells: Vec<MapCell>) -> Result<Self, Self::Error> {
        Self::new(cells).ok_or(PreparedMapError::WrongCellCount)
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
pub enum WindowMask {
    Clear,
    Applied,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColourBlending {
    Off,
    On,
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
