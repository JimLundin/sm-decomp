use render::Colour;
use types::Area;

use crate::landing_load::content::FillTile;
use crate::landing_load::state::{CellPriority, ColourRow, RoomEntrance, Selection};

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
    pub backdrop: Colour,
    pub first_map: &'static [Run],
    pub second_map: &'static [Run],
}

const TOP_BAND: Run = Run {
    cells: 127,
    tile: FillTile::TopBand,
    row: ColourRow::TOP_BAND,
    priority: CellPriority::Front,
};

const FIRST_BLANK: Run = Run {
    cells: 896,
    tile: FillTile::FirstBlank,
    row: ColourRow::FIRST,
    priority: CellPriority::Behind,
};

const SECOND_BLANK: Run = Run {
    cells: 1023,
    tile: FillTile::SecondBlank,
    row: ColourRow::FIRST,
    priority: CellPriority::Behind,
};

impl Rules {
    #[must_use]
    pub const fn reference() -> Self {
        Self {
            arrival: Selection {
                area: Area::Crateria,
                entrance: RoomEntrance::LandingSite,
            },
            backdrop: Colour::BLACK,
            first_map: &[TOP_BAND, FIRST_BLANK],
            second_map: &[SECOND_BLANK],
        }
    }
}
