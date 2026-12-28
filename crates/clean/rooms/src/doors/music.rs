use serde::{Deserialize, Serialize};
use sound::{
    MusicAdmission, MusicChange, MusicHeard, MusicPasses, MusicReply, MusicRequest, MusicSet,
    MusicTrackSelection,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomMusic {
    pub set: Option<MusicSet>,
    pub track: Option<MusicHeard>,
}

impl RoomMusic {
    pub(crate) fn set_requests(&self, current: &MusicReply) -> Option<[MusicRequest; 2]> {
        let set = self.set.as_ref()?;
        if current.set.as_ref() == Some(set) {
            None
        } else {
            Some([
                MusicRequest::stop(),
                MusicRequest::usual(MusicChange::Set(set.clone())),
            ])
        }
    }

    fn track_change(
        &self,
        heard: &MusicHeard,
        track: &MusicTrackSelection,
        current: &MusicReply,
    ) -> Option<MusicChange> {
        if self.set == current.set && heard == &current.track {
            None
        } else {
            Some(MusicChange::SelectedTrack(track.clone()))
        }
    }

    pub(crate) fn track_request(&self, current: &MusicReply) -> Option<MusicRequest> {
        let heard = self.track.as_ref()?;
        let change = match heard {
            MusicHeard::Silence => Some(MusicChange::Silence),
            MusicHeard::Track(track) => self.track_change(heard, track, current),
        }?;
        Some(MusicRequest {
            change,
            delay: MusicPasses::MINIMUM,
            admission: MusicAdmission::KeepAtSeven,
        })
    }
}
