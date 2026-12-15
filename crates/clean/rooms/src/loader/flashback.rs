use serde::{Deserialize, Serialize};

use crate::intro_rooms::state::{CollisionGrid, IntroActor, RoomStart};
use crate::intro_rooms::{RoomCue, place_samus_in_intro_room, show_intro_room};
use crate::loader::content::FlashbackRooms;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlashbackLoad {
    pub start: RoomStart,
    pub done: FlashbackLoadProgress,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "bool", into = "bool")]
pub enum FlashbackLoadProgress {
    Waiting,
    Placed,
}

impl From<bool> for FlashbackLoadProgress {
    fn from(placed: bool) -> Self {
        if placed { Self::Placed } else { Self::Waiting }
    }
}

impl From<FlashbackLoadProgress> for bool {
    fn from(progress: FlashbackLoadProgress) -> Self {
        progress == FlashbackLoadProgress::Placed
    }
}

impl FlashbackLoad {
    #[must_use]
    pub const fn new(start: RoomStart) -> Self {
        Self {
            start,
            done: FlashbackLoadProgress::Waiting,
        }
    }

    pub fn turn(&mut self, rooms: &FlashbackRooms, her: &mut IntroActor) -> Option<CollisionGrid> {
        if self.done == FlashbackLoadProgress::Placed {
            return None;
        }
        let start = self.start;
        let content = rooms.of(start);
        let mut grid = content.clone();
        show_intro_room(&mut grid, RoomCue::Opens { start, content });
        place_samus_in_intro_room(her, start);
        self.done = FlashbackLoadProgress::Placed;
        Some(grid)
    }
}
