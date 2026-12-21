use crate::intro_rooms::state::{CollisionGrid, RoomStart};
use types::room_cell::Mark;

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
    grid.size = content.size;
    for (index, loaded) in content.cells.iter().enumerate() {
        let Some(cell) = grid.cells.get_mut(index) else {
            break;
        };
        cell.kind = loaded.kind;
        cell.look = loaded.look;
    }
    match marks_on_opening(start) {
        MarksOnOpening::Cleared => {
            for cell in &mut grid.cells {
                cell.mark = Mark::Number(0);
            }
        }
        MarksOnOpening::Kept => {}
    }
}
