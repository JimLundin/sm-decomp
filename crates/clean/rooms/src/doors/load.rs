use sound::MusicRequest;
use types::DoorwayId;

use crate::doors::contents::ContentsProgress;
use crate::doors::io::Exports;
use crate::doors::passage::Doors;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomLoadCompletion {
    pub doorway: DoorwayId,
    pub placement_music: Vec<MusicRequest>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomLoadCompletionRefusal {
    Missing,
    OtherDoorway {
        asked: DoorwayId,
        completed: DoorwayId,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub struct AskedLoad {
    doorway: DoorwayId,
}

impl AskedLoad {
    pub const fn through(doorway: DoorwayId) -> Self {
        Self { doorway }
    }
}

#[derive(Debug)]
pub struct PendingRoomLoad<'e> {
    asked: AskedLoad,
    doors: &'e mut Doors,
}

impl Exports {
    pub const fn room_load(&mut self) -> Option<PendingRoomLoad<'_>> {
        match self.asked_load.take() {
            Some(asked) => Some(PendingRoomLoad {
                asked,
                doors: &mut self.doors,
            }),
            None => None,
        }
    }
}

impl PendingRoomLoad<'_> {
    #[must_use]
    pub const fn doorway(&self) -> DoorwayId {
        self.asked.doorway
    }

    pub fn loaded(
        self,
        reply: Option<RoomLoadCompletion>,
    ) -> Result<(), RoomLoadCompletionRefusal> {
        let completion = reply.ok_or(RoomLoadCompletionRefusal::Missing)?;
        let asked = self.asked.doorway;
        if completion.doorway != asked {
            return Err(RoomLoadCompletionRefusal::OtherDoorway {
                asked,
                completed: completion.doorway,
            });
        }
        if let Doors::Passing(passage) = self.doors {
            passage.pending_music = completion.placement_music;
            passage.contents = ContentsProgress::BeforeSet;
        }
        Ok(())
    }
}
