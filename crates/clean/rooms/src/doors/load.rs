use sound::MusicRequest;
use types::DoorwayId;

use crate::doors::contents::ContentsProgress;
use crate::doors::io::{Exports, RoomLoadRequest};
use crate::doors::passage::Passage;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomLoadCompletion {
    pub doorway: DoorwayId,
    pub placement_music: Vec<MusicRequest>,
    pub pending_draws: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomLoadCompletionRefusal {
    Missing,
    OtherDoorway {
        asked: DoorwayId,
        completed: DoorwayId,
    },
}

#[derive(Debug)]
#[must_use]
pub struct PendingRoomLoad<'e> {
    doorway: DoorwayId,
    passage: &'e mut Passage,
    request: &'e mut RoomLoadRequest,
}

impl Exports {
    pub fn room_load(&mut self) -> Option<PendingRoomLoad<'_>> {
        let (doorway, passage, request) = self.asked_passage()?;
        Some(PendingRoomLoad {
            doorway,
            passage,
            request,
        })
    }
}

impl PendingRoomLoad<'_> {
    #[must_use]
    pub const fn doorway(&self) -> DoorwayId {
        self.doorway
    }

    pub fn loaded(
        self,
        reply: Option<RoomLoadCompletion>,
    ) -> Result<(), RoomLoadCompletionRefusal> {
        *self.request = RoomLoadRequest::None;
        let completion = reply.ok_or(RoomLoadCompletionRefusal::Missing)?;
        let asked = self.doorway;
        if completion.doorway != asked {
            return Err(RoomLoadCompletionRefusal::OtherDoorway {
                asked,
                completed: completion.doorway,
            });
        }
        self.passage.accept_load(completion);
        Ok(())
    }

    pub const fn failed(self) {
        *self.request = RoomLoadRequest::None;
    }
}

impl Passage {
    fn accept_load(&mut self, completion: RoomLoadCompletion) {
        self.pending_music = completion.placement_music;
        self.pending_draws = completion.pending_draws;
        self.contents = ContentsProgress::BeforeSet;
    }
}
