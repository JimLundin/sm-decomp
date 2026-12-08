use serde::{Deserialize, Serialize};

use crate::intro_rooms::state::{CollisionGrid, IntroActor, RoomStart};
use crate::intro_rooms::{RoomCue, place_samus_in_intro_room, show_intro_room};
use crate::loader::content::FlashbackRooms;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntroRoom {
    pub grid: CollisionGrid,
    pub her: IntroActor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlashbackLoad {
    pub start: RoomStart,
    pub done: bool,
}

impl FlashbackLoad {
    #[must_use]
    pub const fn new(start: RoomStart) -> Self {
        Self { start, done: false }
    }

    pub fn turn(&mut self, intro: &mut IntroRoom, rooms: &FlashbackRooms) {
        if self.done {
            return;
        }
        let start = self.start;
        show_intro_room(
            &mut intro.grid,
            RoomCue::Opens {
                start,
                content: rooms.of(start),
            },
        );
        place_samus_in_intro_room(&mut intro.her, start);
        self.done = true;
    }
}
