use serde::{Deserialize, Serialize};
use types::{Look, Pair, Picture, Screen};

use crate::grid::{Place, at, plus};
use crate::inputs::{
    AreaMap, FrameCount, FrameInputs, MiniMapInputs, MiniMapTurn, MiniMapWake, MotherBrainFall,
};
use crate::layout::HER_CELL;
use crate::pictures::HudPictures;
use crate::rules::{Boss, Rules};
use crate::state::{HudState, MiniMapPower};
use crate::step::{HudContent, HudLook};
use crate::tile::{BLINK, CHARTED, EXPLORED, Tile};

const SCREEN_PX: u16 = 256;
const BLOCK_PX: u16 = 16;
const MAP_COLUMNS: i32 = 64;
const LAST_OF_FIRST_COLUMNS: i32 = 1;
const FIRST_OF_LAST_COLUMNS: i32 = 62;
const PICTURE_NUMBER_MODULUS: u16 = 512;

const HERE: Place = at(0, 0);
const ALONG_AND_UP: Place = at(32, -1);
const BACK_AND_DOWN: Place = at(-32, 1);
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
    state: ALONG_AND_UP,
    picture: ALONG_AND_UP,
};

const LAST_COLUMNS_SHIFT: Reading = Reading {
    state: BACK_AND_DOWN,
    picture: HERE,
};

const fn reading(column: i32) -> Reading {
    if column <= LAST_OF_FIRST_COLUMNS {
        FIRST_COLUMNS_SHIFT
    } else if column >= FIRST_OF_LAST_COLUMNS {
        LAST_COLUMNS_SHIFT
    } else {
        DIRECT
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

const COLUMNS: [i32; 5] = [-2, -1, 0, 1, 2];
const ROWS: [i32; 3] = [-1, 0, 1];
pub type OpeningPreview = [[PreviewCell; COLUMNS.len()]; ROWS.len()];

fn screen_cell(room: Place, screen: Screen) -> Place {
    at(
        room.x
            .saturating_add(i32::from(screen.x))
            .rem_euclid(MAP_COLUMNS),
        room.y.saturating_add(i32::from(screen.y)),
    )
}

const fn her_screen(position: Pair<u16>) -> Screen {
    Screen {
        x: position.x / SCREEN_PX,
        y: position.y / SCREEN_PX,
    }
}

const fn is_diagonal(picture: Picture, diagonal: Picture) -> bool {
    picture.index() % PICTURE_NUMBER_MODULUS == diagonal.index() % PICTURE_NUMBER_MODULUS
}

fn window() -> impl Iterator<Item = (Place, Place)> {
    ROWS.into_iter().flat_map(|y| {
        COLUMNS.map(|x| {
            let offset = at(x, y);
            (plus(HER_CELL, offset), offset)
        })
    })
}

fn preview_cells(preview: &OpeningPreview) -> impl Iterator<Item = (Place, PreviewCell)> {
    ROWS.into_iter().zip(preview).flat_map(|(y, cells)| {
        COLUMNS
            .into_iter()
            .zip(cells)
            .map(move |(x, &cell)| (plus(HER_CELL, at(x, y)), cell))
    })
}

impl HudState {
    pub(crate) const fn mini_map_turned_on(&mut self, turned_on: MiniMapWake) {
        if matches!(turned_on, MiniMapWake::TurnOn) {
            self.mini_map = MiniMapPower::On;
        }
    }

    pub(crate) fn mini_map_turn(&mut self, content: HudContent<'_>, inputs: &FrameInputs) {
        let mini_map = &inputs.mini_map;
        self.mini_map_turned_on(mini_map.turned_on);
        if inputs.mother_brain_falls == MotherBrainFall::Falls {
            self.boss_blanks_the_map(content.look, Boss::MotherBrain, mini_map.room.cell);
        }
        if self.mini_map_updates(mini_map) {
            self.explore_and_draw_mini_map(content, mini_map, inputs.frame);
        }
    }

    fn mini_map_updates(&self, inputs: &MiniMapInputs) -> bool {
        let blocks = inputs.room.blocks;
        inputs.runs == MiniMapTurn::Runs
            && self.mini_map == MiniMapPower::On
            && inputs.position.x / BLOCK_PX < blocks.x
            && inputs.position.y / BLOCK_PX < blocks.y
    }

    fn explore_and_draw_mini_map(
        &mut self,
        content: HudContent<'_>,
        inputs: &MiniMapInputs,
        frame: FrameCount,
    ) {
        let her = screen_cell(inputs.room.cell, her_screen(inputs.position));
        self.explored.insert(her);
        let reading = reading(her.x);
        for (place, offset) in window() {
            let cell =
                self.window_cell(content, inputs.map_collected, reading.at(plus(her, offset)));
            self.grid.set(place, cell.tile(content.look.pictures));
        }
        if let WindowCell::Explored(look) =
            self.window_cell(content, inputs.map_collected, reading.at(her))
            && is_diagonal(look.picture, content.look.pictures.diagonal)
        {
            self.explored.insert(plus(her, ABOVE));
        }
        self.her_blink(content.look.rules, frame);
    }

    pub(crate) fn draw_opening_preview(
        &mut self,
        look: HudLook<'_>,
        preview: &OpeningPreview,
        frame: FrameCount,
    ) {
        for (place, cell) in preview_cells(preview) {
            self.grid.set(place, cell.window_cell().tile(look.pictures));
        }
        self.her_blink(look.rules, frame);
    }

    fn her_blink(&mut self, rules: &Rules, frame: FrameCount) {
        if rules.her_blink.first_half(frame)
            && let Some(drawn) = self.grid.get(HER_CELL)
        {
            self.grid.set(HER_CELL, drawn.in_colours(BLINK));
        }
    }

    pub fn boss_blanks_the_map(&mut self, look: HudLook<'_>, boss: Boss, room: Place) {
        for (place, _) in window() {
            self.grid.set(place, WindowCell::Blank.tile(look.pictures));
        }
        for &screen in &look.rules.boss_screens[boss] {
            self.explored.insert(screen_cell(room, screen));
        }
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
        if self.explored.contains(reading.state) {
            WindowCell::Explored(look)
        } else if area_map == AreaMap::Collected && content.map.charted.contains(reading.state) {
            WindowCell::Charted(look)
        } else {
            WindowCell::Blank
        }
    }
}
