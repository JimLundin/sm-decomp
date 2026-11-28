//! The Landing Site load after the flight to Zebes: the State the load carries from one receipt
//! to the next, saved and restored whole.
//!
//! Lengths and progress are counted in bytes. Relations between fields (an upload's accepted
//! count within its length) are the importer's.

use std::collections::BTreeSet;

use enum_map::Enum;
use serde::{Deserialize, Serialize};

use crate::Colour;
use crate::brightness::Brightness;
use crate::{Area, Picture, Set};

/// Where the pending load takes her: the Landing Site, or a destination another load takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Destination {
    /// Crateria's Landing Site, the destination this load takes.
    LandingSite,
    /// Any other destination: its own load takes it.
    Elsewhere,
}

/// The entrance of the selected area she comes in by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoomEntrance {
    /// The Ceres shaft the flight left from.
    CeresShaft,
    /// Crateria's Landing Site.
    LandingSite,
}

/// The area and entrance the game is set to load.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Selection {
    /// The area.
    pub area: Area,
    /// Its entrance.
    pub entrance: RoomEntrance,
}

/// One cell of the explored map, by its index.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct MapSquare(pub u16);

/// Whether the map can be shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MapAvailability {
    /// The map is available.
    Available,
    /// The map is not available.
    Unavailable,
}

/// An explored map: the cells she has explored, and whether the map can be shown.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExploredMap {
    /// The cells explored.
    pub explored: BTreeSet<MapSquare>,
    /// Whether the map is available.
    pub availability: MapAvailability,
}

/// A piece of content the load uploads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum UploadContent {
    /// The HUD's graphics.
    HudGraphics,
    /// The sprite graphics every room shares.
    SpriteGraphics,
}

/// A named place in video memory an upload goes to; where it sits is the platform's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum UploadDestination {
    /// The page of the HUD's graphics.
    HudPage,
    /// The page of the sprites' graphics.
    SpritePage,
}

/// A count of bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Bytes(pub u32);

/// An upload: which content goes to which destination, its length and how much of it the
/// platform has accepted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Upload {
    /// The content uploaded.
    pub content: UploadContent,
    /// Where it goes.
    pub destination: UploadDestination,
    /// Its whole length.
    pub length: Bytes,
    /// The bytes the platform has accepted so far.
    pub accepted: Bytes,
}

/// Where the load stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LoadPhase {
    /// The load has not begun: it waits for a work opening.
    Pending,
    /// The common sprite graphics are uploading; it keeps the upload in progress.
    Sprites(Upload),
    /// The load is ready for its tilemaps.
    Ready,
}

/// The colour row a cell is drawn with, 0 to 7.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColourRow {
    /// Row 0.
    Row0,
    /// Row 1.
    Row1,
    /// Row 2.
    Row2,
    /// Row 3.
    Row3,
    /// Row 4.
    Row4,
    /// Row 5.
    Row5,
    /// Row 6.
    Row6,
    /// Row 7.
    Row7,
}

/// Every colour row, in order.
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
    /// The row of this number, if it is one (0 to 7).
    #[must_use]
    pub fn new(row: u8) -> Option<Self> {
        COLOUR_ROWS
            .into_iter()
            .find(|candidate| candidate.get() == row)
    }

    /// Its number, 0 to 7.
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

/// Whether a cell is drawn in front of sprites of the lower priorities or behind them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CellPriority {
    /// In front.
    Front,
    /// Behind.
    Behind,
}

/// One unflipped cell of a prepared map: its tile, its colour row and its priority.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapCell {
    /// The tile it shows, a content identity.
    pub tile: Picture,
    /// The colour row it is drawn with.
    pub row: ColourRow,
    /// Its priority.
    pub priority: CellPriority,
}

/// How many cells of a prepared map the load holds: its first 1,024.
pub const MAP_CELLS: usize = 1024;

/// The first 1,024 cells of a prepared map, in order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Vec<MapCell>", into = "Vec<MapCell>")]
pub struct PreparedMap(Vec<MapCell>);

impl PreparedMap {
    /// The map of these cells, if there are 1,024 of them.
    #[must_use]
    pub fn new(cells: Vec<MapCell>) -> Option<Self> {
        (cells.len() == MAP_CELLS).then_some(Self(cells))
    }

    /// The map with every cell `cell`.
    #[must_use]
    pub fn filled(cell: MapCell) -> Self {
        Self(vec![cell; MAP_CELLS])
    }

    /// Its cells, in order.
    #[must_use]
    pub fn cells(&self) -> &[MapCell] {
        &self.0
    }

    /// Its cells, in order, to change in place; there stay 1,024 of them.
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

/// A layer the screen can draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum Layer {
    /// Background 1.
    Bg1,
    /// Background 2.
    Bg2,
    /// Background 3.
    Bg3,
    /// The objects: the sprites.
    Objects,
}

/// The screen's background mode, which decides how its backgrounds are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackgroundMode(pub u8);

/// Where background 3 is drawn among the layers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Bg3Placement {
    /// In its usual place among the layers.
    Usual,
    /// In front of every other layer.
    Front,
}

/// The size of the backgrounds' tiles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TileSize {
    /// Small tiles.
    Small,
    /// Large tiles.
    Large,
}

/// The two sizes objects come in, each a square's side in px.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObjectSizes {
    /// The smaller size.
    pub small: u8,
    /// The larger size.
    pub large: u8,
}

/// Whether a part of the screen's drawing is in use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Use {
    /// In use.
    On,
    /// Not in use.
    Off,
}

/// How the screen's lines are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Scanning {
    /// Every line each frame.
    Noninterlaced,
    /// Alternate lines each frame.
    Interlaced,
}

/// The largest mosaic block size.
const LARGEST_BLOCK: u8 = 15;

/// The mosaic's block size, 0 (no mosaic) to 15.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct MosaicSize(u8);

impl MosaicSize {
    /// Block size 0: no mosaic.
    pub const NONE: Self = Self(0);

    /// The size of this number, if it is one (0 to 15).
    #[must_use]
    pub const fn new(size: u8) -> Option<Self> {
        if size <= LARGEST_BLOCK {
            Some(Self(size))
        } else {
            None
        }
    }

    /// Its number, 0 to 15.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

impl TryFrom<u8> for MosaicSize {
    type Error = &'static str;

    fn try_from(size: u8) -> Result<Self, Self::Error> {
        Self::new(size).ok_or("a mosaic block size is 0 to 15")
    }
}

impl From<MosaicSize> for u8 {
    fn from(size: MosaicSize) -> Self {
        size.get()
    }
}

/// The mosaic: its block size and the layers it applies to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mosaic {
    /// The block size.
    pub size: MosaicSize,
    /// The layers it applies to.
    pub layers: Set<Layer>,
}

/// The screen's display settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisplaySettings {
    /// Whether the screen is blank, and its brightness.
    pub brightness: Brightness,
    /// The background mode.
    pub mode: BackgroundMode,
    /// Where background 3 is drawn.
    pub bg3: Bg3Placement,
    /// The backgrounds' tile size.
    pub tiles: TileSize,
    /// The objects' two sizes.
    pub object_sizes: ObjectSizes,
    /// The layers on the primary image.
    pub primary: Set<Layer>,
    /// The layers on the secondary image.
    pub secondary: Set<Layer>,
    /// Whether windows are in use.
    pub windows: Use,
    /// Whether colour blending is in use.
    pub blending: Use,
    /// How the lines are drawn.
    pub scanning: Scanning,
    /// The mosaic.
    pub mosaic: Mosaic,
}

/// The display settings in force, and those waiting for the next publication.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Display {
    /// The settings in force.
    pub live: DisplaySettings,
    /// The settings waiting for the next publication.
    pub next: DisplaySettings,
}

/// The colour shown behind every layer, and what is requested for the next publication.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Colours {
    /// The colour behind every layer, in force.
    pub backdrop: Colour,
    /// The colour written at the next publication, as requested; none if none is requested.
    pub queued: Option<Colour>,
}

/// The Landing Site load's complete State. A caller may build any snapshot the types allow,
/// read it back, carry it forward and restore it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LandingLoadState {
    /// The pending destination.
    pub destination: Destination,
    /// Where the load stands, with the upload in progress.
    pub phase: LoadPhase,
    /// The area and entrance selected.
    pub selection: Selection,
    /// The active explored map.
    pub explored: ExploredMap,
    /// The uploads finished, in order.
    pub finished: Vec<UploadContent>,
    /// The first prepared map, which the tilemap upload later takes.
    pub first_map: PreparedMap,
    /// The second prepared map.
    pub second_map: PreparedMap,
    /// The display settings.
    pub display: Display,
    /// The colour behind every layer, and what is requested for the next publication.
    pub colours: Colours,
}
