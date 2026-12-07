use serde::{Deserialize, Serialize};
pub const REQUEST_DELAY: u16 = 8;
const TUNE_STARTS_AFTER_LOADING: u16 = 14;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tune {
    OpeningFirst,
    OpeningSecond,
    Pages,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MusicRequest {
    Stop,
    Load(Tune),
    Play { after: u16 },
}

impl MusicRequest {
    #[must_use]
    pub const fn delay(self) -> u16 {
        match self {
            Self::Stop | Self::Load(_) => REQUEST_DELAY,
            Self::Play { after } => after,
        }
    }
}

#[must_use]
pub const fn tune_asked_for(tune: Tune) -> [MusicRequest; 2] {
    [MusicRequest::Stop, MusicRequest::Load(tune)]
}

#[must_use]
pub const fn tune_asked_to_follow(tune: Tune) -> [MusicRequest; 3] {
    let [stop, load] = tune_asked_for(tune);
    [
        stop,
        load,
        MusicRequest::Play {
            after: TUNE_STARTS_AFTER_LOADING,
        },
    ]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrackReply {
    TrackWaits,
    NoneWaits,
}
