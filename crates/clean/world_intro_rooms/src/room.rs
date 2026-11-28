//! Spec: `ShowIntroRoom`. Each flashback opens its own room for the demo to play in.

use types::intro_rooms::{CellMark, CollisionGrid, IntroRoomContent, RoomStart};

/// What the intro asks of the room on a frame of its played scenes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomCue<'a> {
    /// A flashback starts, opening its room from this content.
    Opens {
        /// Which flashback starts.
        start: RoomStart,
        /// The size of the grid it opens and its loaded cells.
        content: &'a IntroRoomContent,
    },
    /// A room turn, or a cut between turns, with no start.
    Continues,
}

/// What a flashback's start does to the cell marks.
enum MarksOnOpening {
    /// Every backed cell's mark becomes neutral.
    Cleared,
    /// Every mark stays as it was.
    Kept,
}

/// Spec: `ShowIntroRoom`. The fight clears the marks; the discovery keeps them.
const fn marks_on_opening(start: RoomStart) -> MarksOnOpening {
    match start {
        RoomStart::Fight => MarksOnOpening::Cleared,
        RoomStart::Discovery => MarksOnOpening::Kept,
    }
}

/// Spec: `ShowIntroRoom`. A start opens the flashback's room; without one the room is kept.
///
/// The start sets the grid to the size the content opens and lays the content's blocks, kind
/// and look as given, over the backed cells from the room's top left.
pub fn show_intro_room(grid: &mut CollisionGrid, cue: RoomCue<'_>) {
    match cue {
        RoomCue::Opens { start, content } => open(grid, start, content),
        RoomCue::Continues => {}
    }
}

/// Opens the started flashback's room.
///
/// The loaded cells are whole rows of the new width, so laying them one after another from the
/// first backed cell puts row `r` at cell `r × width` of the new width. Each block is placed
/// whole, its kind and look exactly as the content gives them. The backed cells past the loaded
/// ones keep their blocks.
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
