use serde::{Deserialize, Serialize};
use types::{Look, Pair, Picture, Screen};

use crate::grid::{Place, at, plus};
use crate::inputs::{
    AreaMap, FrameCount, FrameInputs, MiniMapInputs, MiniMapTurn, MiniMapWake, MotherBrainFall,
};
use crate::layout::SAMUS_CELL;
use crate::pictures::HudPictures;
use crate::rules::{Boss, Rules};
use crate::state::{HudState, MiniMapPower};
use crate::step::{HudContent, HudLook};
use crate::tile::{BLINK, CHARTED, EXPLORED, Tile};

const SCREEN_PX: u16 = 256;
const BLOCK_PX: u16 = 16;
const MAP_COLUMNS: i32 = 64;
const LEFT_SEAM_END: i32 = 1;
const RIGHT_SEAM_START: i32 = 62;
const PICTURE_NUMBER_MODULUS: u16 = 512;

const HERE: Place = at(0, 0);
const WRAP_FROM_LEFT: Place = at(32, -1);
const WRAP_FROM_RIGHT: Place = at(-32, 1);
const ABOVE: Place = at(0, -1);

#[derive(Clone, Copy)]
struct Reading {
    state: Place,
    picture: Place,
}

impl Reading {
    const fn at(self, seen: Place) -> Self {
        Self {
            state: plus(seen, self.state),
            picture: plus(seen, self.picture),
        }
    }
}

const DIRECT: Reading = Reading {
    state: HERE,
    picture: HERE,
};

const FIRST_COLUMNS_SHIFT: Reading = Reading {
    state: WRAP_FROM_LEFT,
    picture: WRAP_FROM_LEFT,
};

const LAST_COLUMNS_SHIFT: Reading = Reading {
    state: WRAP_FROM_RIGHT,
    picture: HERE,
};

const fn reading(column: i32) -> Reading {
    match column {
        ..=LEFT_SEAM_END => FIRST_COLUMNS_SHIFT,
        RIGHT_SEAM_START.. => LAST_COLUMNS_SHIFT,
        _ => DIRECT,
    }
}

#[derive(Clone, Copy)]
enum WindowCell {
    Explored(Look),
    Charted(Look),
    Blank,
}

impl WindowCell {
    const fn tile(self, pictures: &HudPictures) -> Tile {
        match self {
            Self::Explored(look) => Tile::new(look, EXPLORED),
            Self::Charted(look) => Tile::new(look, CHARTED),
            Self::Blank => Tile::new(pictures.map_blank, CHARTED),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum PreviewCell {
    Empty,
    Shows(Look),
}

impl PreviewCell {
    const fn window_cell(self) -> WindowCell {
        match self {
            Self::Empty => WindowCell::Blank,
            Self::Shows(look) => WindowCell::Explored(look),
        }
    }
}

const PREVIEW_COLUMNS: usize = 5;
const PREVIEW_ROWS: usize = 3;
const COLUMNS: [i32; PREVIEW_COLUMNS] = [-2, -1, 0, 1, 2];
const ROWS: [i32; PREVIEW_ROWS] = [-1, 0, 1];
pub type OpeningPreview = [[PreviewCell; PREVIEW_COLUMNS]; PREVIEW_ROWS];

fn screen_cell(room: Place, screen: Screen) -> Place {
    at(
        room.x
            .saturating_add(i32::from(screen.x))
            .rem_euclid(MAP_COLUMNS),
        room.y.saturating_add(i32::from(screen.y)),
    )
}

const fn samus_screen(position: Pair<u16>) -> Screen {
    Screen {
        x: position.x / SCREEN_PX,
        y: position.y / SCREEN_PX,
    }
}

const fn is_diagonal(picture: Picture, diagonal: Picture) -> bool {
    picture.index() % PICTURE_NUMBER_MODULUS == diagonal.index() % PICTURE_NUMBER_MODULUS
}

fn window_offsets() -> impl Iterator<Item = Place> {
    ROWS.into_iter().flat_map(|y| COLUMNS.map(|x| at(x, y)))
}

struct PlacedPreviewCell {
    place: Place,
    cell: PreviewCell,
}

fn preview_cells(preview: &OpeningPreview) -> impl Iterator<Item = PlacedPreviewCell> {
    ROWS.into_iter().zip(preview).flat_map(|(y, cells)| {
        COLUMNS
            .into_iter()
            .zip(cells)
            .map(move |(x, &cell)| PlacedPreviewCell {
                place: plus(SAMUS_CELL, at(x, y)),
                cell,
            })
    })
}

impl HudState {
    pub(crate) const fn apply_map_wake(&mut self, turned_on: MiniMapWake) {
        if matches!(turned_on, MiniMapWake::TurnOn) {
            self.mini_map = MiniMapPower::On;
        }
    }

    pub(crate) fn mini_map_turn(&mut self, content: HudContent<'_>, inputs: &FrameInputs) {
        let mini_map = &inputs.mini_map;
        self.apply_map_wake(mini_map.turned_on);
        if inputs.mother_brain_falls == MotherBrainFall::Falls {
            self.blank_boss_map(content.look, Boss::MotherBrain, mini_map.room.cell);
        }
        if self.can_explore(mini_map) {
            self.explore_mini_map(content, mini_map, inputs.frame);
        }
    }

    fn can_explore(&self, inputs: &MiniMapInputs) -> bool {
        let blocks = inputs.room.blocks;
        inputs.runs == MiniMapTurn::Runs
            && self.mini_map == MiniMapPower::On
            && inputs.position.x / BLOCK_PX < blocks.x
            && inputs.position.y / BLOCK_PX < blocks.y
    }

    fn explore_mini_map(
        &mut self,
        content: HudContent<'_>,
        inputs: &MiniMapInputs,
        frame: FrameCount,
    ) {
        let samus = screen_cell(inputs.room.cell, samus_screen(inputs.position));
        self.explored.insert(samus);
        let reading = reading(samus.x);
        for offset in window_offsets() {
            let place = plus(SAMUS_CELL, offset);
            let cell = self.window_cell(
                content,
                inputs.map_collected,
                reading.at(plus(samus, offset)),
            );
            self.grid.set(place, cell.tile(content.look.pictures));
        }
        if matches!(
            self.window_cell(content, inputs.map_collected, reading.at(samus)),
            WindowCell::Explored(look) if is_diagonal(look.picture, content.look.pictures.diagonal)
        ) {
            self.explored.insert(plus(samus, ABOVE));
        }
        self.samus_blink(content.look.rules, frame);
    }

    pub(crate) fn draw_opening_preview(
        &mut self,
        look: HudLook<'_>,
        preview: &OpeningPreview,
        frame: FrameCount,
    ) {
        for PlacedPreviewCell { place, cell } in preview_cells(preview) {
            self.grid.set(place, cell.window_cell().tile(look.pictures));
        }
        self.samus_blink(look.rules, frame);
    }

    fn samus_blink(&mut self, rules: &Rules, frame: FrameCount) {
        if let Some(drawn) = self
            .grid
            .get(SAMUS_CELL)
            .filter(|_| rules.samus_blink.is_first_half(frame))
        {
            self.grid.set(SAMUS_CELL, drawn.in_colours(BLINK));
        }
    }

    pub fn blank_boss_map(&mut self, look: HudLook<'_>, boss: Boss, room: Place) {
        for offset in window_offsets() {
            self.grid.set(
                plus(SAMUS_CELL, offset),
                WindowCell::Blank.tile(look.pictures),
            );
        }
        self.explored.extend(
            look.rules.boss_screens[boss]
                .iter()
                .map(|&screen| screen_cell(room, screen)),
        );
        self.mini_map = MiniMapPower::Off;
    }

    fn window_cell(
        &self,
        content: HudContent<'_>,
        area_map: AreaMap,
        reading: Reading,
    ) -> WindowCell {
        let look = content
            .map
            .pictures
            .get(reading.picture)
            .unwrap_or(content.look.pictures.map_blank);
        if self.explored.has_place(reading.state) {
            WindowCell::Explored(look)
        } else if area_map == AreaMap::Collected && content.map.charted.has_place(reading.state) {
            WindowCell::Charted(look)
        } else {
            WindowCell::Blank
        }
    }
}
