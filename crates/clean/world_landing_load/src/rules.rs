//! The load's rules: what it selects, the landed view's settings and how it fills the prepared
//! maps. [`Rules::reference`] holds the spec's values.

use types::Colour;
use types::brightness::{Blanking, Brightness, Level};
use types::landing_load::{
    BackgroundMode, Bg3Placement, CellPriority, ColourRow, DisplaySettings, Layer, Mosaic,
    MosaicSize, ObjectSizes, RoomEntrance, Scanning, Selection, TileSize, Use,
};
use types::{Area, set_of};

use crate::content::FillTile;

/// A run of cells a prepared map is filled with, in cell order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    /// How many cells it covers.
    pub cells: usize,
    /// The tile they show.
    pub tile: FillTile,
    /// Their colour row.
    pub row: ColourRow,
    /// Their priority.
    pub priority: CellPriority,
}

/// The values the load reads. A different `Rules` is an adjusted game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    /// Spec: `LoadSelectsCrateria`. The area and entrance the load selects.
    pub arrival: Selection,
    /// Spec: `LandedViewPrepared`. The landed view's display settings.
    pub landed_view: DisplaySettings,
    /// Spec: `LoadingStaysBlank`. The colour shown behind every layer while the load runs.
    pub backdrop: Colour,
    /// Spec: `LandedViewPrepared`. The runs the first prepared map is filled with; its later
    /// cells keep what they held.
    pub first_map: &'static [Run],
    /// Spec: `LandedViewPrepared`. The runs the second prepared map is filled with; its later
    /// cells keep what they held.
    pub second_map: &'static [Run],
}

/// Spec: `LandedViewPrepared`. The first map's top band: 127 cells of the top band tile in
/// colour row 3, in front.
const TOP_BAND: Run = Run {
    cells: 127,
    tile: FillTile::TopBand,
    row: ColourRow::Row3,
    priority: CellPriority::Front,
};

/// Spec: `LandedViewPrepared`. The first map's next 896 cells: the first blank tile in colour
/// row 0, behind.
const FIRST_BLANK: Run = Run {
    cells: 896,
    tile: FillTile::FirstBlank,
    row: ColourRow::Row0,
    priority: CellPriority::Behind,
};

/// Spec: `LandedViewPrepared`. The second map's first 1,023 cells: the second blank tile in
/// colour row 0, behind.
const SECOND_BLANK: Run = Run {
    cells: 1023,
    tile: FillTile::SecondBlank,
    row: ColourRow::Row0,
    priority: CellPriority::Behind,
};

/// Spec: `LandedViewPrepared`. The landed view's background mode, 1.
const LANDED_MODE: BackgroundMode = BackgroundMode(1);

/// Spec: `LandedViewPrepared`. The landed view's objects: 8×8 and 16×16 px.
const LANDED_OBJECTS: ObjectSizes = ObjectSizes {
    small: 8,
    large: 16,
};

impl Rules {
    /// The spec's values: the vanilla game.
    #[must_use]
    pub fn reference() -> Self {
        Self {
            arrival: Selection {
                area: Area::Crateria,
                entrance: RoomEntrance::LandingSite,
            },
            landed_view: DisplaySettings {
                brightness: Brightness {
                    level: Level::BLACK,
                    blanking: Blanking::Blanked,
                },
                mode: LANDED_MODE,
                bg3: Bg3Placement::Front,
                tiles: TileSize::Small,
                object_sizes: LANDED_OBJECTS,
                primary: set_of([Layer::Bg1, Layer::Bg2, Layer::Bg3, Layer::Objects]),
                secondary: set_of([]),
                windows: Use::Off,
                blending: Use::Off,
                scanning: Scanning::Noninterlaced,
                mosaic: Mosaic {
                    size: MosaicSize::NONE,
                    layers: set_of([]),
                },
            },
            backdrop: Colour::BLACK,
            first_map: &[TOP_BAND, FIRST_BLANK],
            second_map: &[SECOND_BLANK],
        }
    }
}
