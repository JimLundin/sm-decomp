use sound::MusicRequest;
use types::DoorwayId;

use crate::doors::contents::ContentsProgress;
use crate::doors::io::Exports;
use crate::doors::passage::Passage;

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
    passage: &'e mut Passage,
}

impl Exports {
    pub fn room_load(&mut self) -> Option<PendingRoomLoad<'_>> {
        let (asked, passage) = self.asked_passage()?;
        Some(PendingRoomLoad { asked, passage })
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
        self.passage.pending_music = completion.placement_music;
        self.passage.contents = ContentsProgress::BeforeSet;
        Ok(())
    }
}
