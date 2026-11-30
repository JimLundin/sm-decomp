use types::Colour;
use types::brightness::{Blanking, Brightness, Level};
use types::landing_load::{
    BackgroundMode, Bg3Placement, CellPriority, ColourRow, DisplaySettings, Layer, Mosaic,
    MosaicSize, ObjectSizes, RoomEntrance, Scanning, Selection, TileSize, Use,
};
use types::{Area, set_of};

use crate::content::FillTile;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    pub cells: usize,
    pub tile: FillTile,
    pub row: ColourRow,
    pub priority: CellPriority,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    pub arrival: Selection,
    pub landed_view: DisplaySettings,
    pub backdrop: Colour,
    pub first_map: &'static [Run],
    pub second_map: &'static [Run],
}

const TOP_BAND: Run = Run {
    cells: 127,
    tile: FillTile::TopBand,
    row: ColourRow::Row3,
    priority: CellPriority::Front,
};

const FIRST_BLANK: Run = Run {
    cells: 896,
    tile: FillTile::FirstBlank,
    row: ColourRow::Row0,
    priority: CellPriority::Behind,
};

const SECOND_BLANK: Run = Run {
    cells: 1023,
    tile: FillTile::SecondBlank,
    row: ColourRow::Row0,
    priority: CellPriority::Behind,
};

const LANDED_MODE: BackgroundMode = BackgroundMode(1);

const LANDED_OBJECTS: ObjectSizes = ObjectSizes {
    small: 8,
    large: 16,
};

impl Rules {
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
