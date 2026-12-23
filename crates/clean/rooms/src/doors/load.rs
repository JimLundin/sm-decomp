use sound::MusicRequest;
use types::DoorwayId;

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
