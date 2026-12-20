use serde::{Deserialize, Serialize};
use sound::{
    MusicAdmission, MusicChange, MusicHeard, MusicPasses, MusicReply, MusicRequest, MusicSet,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomMusic {
    pub set: Option<MusicSet>,
    pub track: Option<MusicHeard>,
}

impl RoomMusic {
    pub(crate) fn set_requests(&self, current: &MusicReply) -> Vec<MusicRequest> {
        match &self.set {
            Some(set) if current.set.as_ref() != Some(set) => vec![
                MusicRequest::stop(),
                MusicRequest::usual(MusicChange::Set(set.clone())),
            ],
            Some(_) | None => Vec::new(),
        }
    }

    pub(crate) fn track_request(&self, current: &MusicReply) -> Option<MusicRequest> {
        let heard = self.track.as_ref()?;
        let change = match heard {
            MusicHeard::Silence => MusicChange::Silence,
            MusicHeard::Track(_) if self.set == current.set && *heard == current.track => {
                return None;
            }
            MusicHeard::Track(track) => MusicChange::SelectedTrack(track.clone()),
        };
        Some(MusicRequest {
            change,
            delay: MusicPasses::MINIMUM,
            admission: MusicAdmission::KeepAtSeven,
        })
    }
}
