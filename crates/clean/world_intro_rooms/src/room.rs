use types::intro_rooms::{CellMark, CollisionGrid, IntroRoomContent, RoomStart};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomCue<'a> {
    Opens {
        start: RoomStart,
        content: &'a IntroRoomContent,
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

fn open(grid: &mut CollisionGrid, start: RoomStart, content: &IntroRoomContent) {
    grid.size = content.grid_size;
    for (cell, block) in grid.cells.iter_mut().zip(&content.cells) {
        cell.block = *block;
    }
    match marks_on_opening(start) {
        MarksOnOpening::Cleared => {
            for cell in &mut grid.cells {
                cell.mark = CellMark::Neutral;
            }
        }
        MarksOnOpening::Kept => {}
    }
}
