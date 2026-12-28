use crate::intro_rooms::state::{CollisionGrid, RoomStart};
use types::room_cell::{Mark, RoomCell};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomCue<'a> {
    Opens {
        start: RoomStart,
        content: &'a CollisionGrid,
    },
    Continues,
}

enum MarksOnOpening {
    Cleared,
    Kept,
}

const fn marks_on_opening(start: RoomStart) -> MarksOnOpening {
    match start {
        RoomStart::Fight => MarksOnOpening::Cleared,
        RoomStart::Discovery => MarksOnOpening::Kept,
    }
}

pub fn show_intro_room(grid: &mut CollisionGrid, cue: RoomCue<'_>) {
    match cue {
        RoomCue::Opens { start, content } => open(grid, start, content),
        RoomCue::Continues => {}
    }
}

fn open(grid: &mut CollisionGrid, start: RoomStart, content: &CollisionGrid) {
    grid.open(content, &marks_on_opening(start));
}

impl CollisionGrid {
    fn open(&mut self, content: &Self, marks: &MarksOnOpening) {
        let cells = self
            .cells
            .iter()
            .enumerate()
            .map(|(index, cell)| opened_cell(cell, content.cells.get(index), marks))
            .collect();
        self.size = content.size;
        self.cells = cells;
    }
}

fn opened_cell(cell: &RoomCell, loaded: Option<&RoomCell>, marks: &MarksOnOpening) -> RoomCell {
    let shown = loaded.unwrap_or(cell);
    RoomCell {
        kind: shown.kind,
        mark: match marks {
            MarksOnOpening::Cleared => Mark::Number(0),
            MarksOnOpening::Kept => cell.mark.clone(),
        },
        look: shown.look,
    }
}
