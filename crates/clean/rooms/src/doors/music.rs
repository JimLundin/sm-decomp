use serde::{Deserialize, Serialize};
use sound::{
    MusicChange, MusicDelay, MusicHeard, MusicPasses, MusicReply, MusicRequest, MusicSet,
    MusicTrack,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomMusic {
    pub set: Option<MusicSet>,
    pub track: Option<MusicHeard>,
}

const TRACK_DELAY_PASSES: u16 = 8;
const TRACK_DELAY: MusicDelay = MusicDelay::After(MusicPasses::of::<TRACK_DELAY_PASSES>());

const fn usual(change: MusicChange) -> MusicRequest {
    MusicRequest {
        change,
        delay: MusicDelay::Usual,
    }
}

impl RoomMusic {
    pub(crate) fn set_requests(&self, current: &MusicReply) -> Vec<MusicRequest> {
        match &self.set {
            Some(set) if current.set.as_ref() != Some(set) => vec![
                usual(MusicChange::Silence),
                usual(MusicChange::Set(set.clone())),
            ],
            Some(_) | None => Vec::new(),
        }
    }

    pub(crate) fn track_request(&self, current: &MusicReply) -> Option<MusicRequest> {
        let change = match self.track.as_ref()? {
            MusicHeard::Silence => MusicChange::Silence,
            MusicHeard::Track(track) if self.already_playing(track, current) => return None,
            MusicHeard::Track(track) => MusicChange::Track(track.clone()),
        };
        Some(MusicRequest {
            change,
            delay: TRACK_DELAY,
        })
    }

    fn already_playing(&self, track: &MusicTrack, current: &MusicReply) -> bool {
        self.set == current.set
            && matches!(&current.track, MusicHeard::Track(playing) if playing == track)
    }
}
