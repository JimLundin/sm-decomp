use serde::{Deserialize, Serialize};
use types::WholeEnergy;
use types::supplies::Supplies;

use crate::countdown::Countdown;
use crate::inputs::FrameCount;
use crate::map::MapCellSet;
use crate::mini_map::OpeningPreview;
use crate::state::{HudState, MiniMapPower, Selection, Shown};
use crate::step::HudLook;
use crate::tile::{HudGrid, Tile};

pub type UpperRow = [Tile; 32];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct OpeningFrame {
    pub upper_row: UpperRow,
    pub lower_rows: HudGrid,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct NewFileHud {
    pub upper_row: UpperRow,
    pub state: HudState,
}

#[derive(Clone, Copy)]
pub struct OpeningHud<'a> {
    pub opening: &'a OpeningFrame,
    pub preview: &'a OpeningPreview,
    pub frame: FrameCount,
}

impl HudState {
    #[must_use]
    pub fn new_file(
        look: HudLook<'_>,
        OpeningHud {
            opening,
            preview,
            frame,
        }: OpeningHud<'_>,
        fresh_energy: WholeEnergy,
        fresh_supplies: &Supplies,
    ) -> NewFileHud {
        let mut state = Self {
            grid: opening.lower_rows,
            shown: Shown::default(),
            selection: Selection::None,
            explored: MapCellSet::default(),
            mini_map: MiniMapPower::On,
            countdown: Countdown::Dormant,
        };
        state.energy_gauge(look.pictures, fresh_energy, fresh_supplies);
        state.draw_opening_preview(look, preview, frame);
        NewFileHud {
            upper_row: opening.upper_row,
            state,
        }
    }
}
