use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub movement: Option<player::movement::Samus>,
    pub figure: Option<player::appearance::Figure>,
    pub mode: Option<ModeState>,
    pub appearance: Option<player::appearance::AppearanceState>,
    pub camera: Option<camera::Camera>,
    pub progress: Option<session::progress::Progress>,
    pub projectiles: Option<Box<projectiles::State>>,
    pub audio: Option<Box<sound::State>>,
    pub video: Option<VideoState>,
    pub cartridge: Option<Box<crate::production::played::front_end::Cartridge>>,
    pub frame_clock: Option<crate::production::played::frame::State>,
}

use crate::production::played::room_video::RoomVideo;
use crate::state::video::Video;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VideoState {
    Platform(Box<Video>),
    Room(Box<RoomVideo>),
}

impl VideoState {
    #[must_use]
    pub fn image(&self) -> &Video {
        match self {
            Self::Platform(video) => video,
            Self::Room(room) => &room.video,
        }
    }

    pub(crate) fn platform(&self) -> Option<&Video> {
        if let Self::Platform(video) = self {
            Some(video)
        } else {
            None
        }
    }

    pub(crate) fn platform_mut(&mut self) -> Option<&mut Video> {
        if let Self::Platform(video) = self {
            Some(video)
        } else {
            None
        }
    }

    pub(crate) fn into_platform(self) -> Option<Box<Video>> {
        if let Self::Platform(video) = self {
            Some(video)
        } else {
            None
        }
    }

    pub(crate) fn room(&self) -> Option<&RoomVideo> {
        if let Self::Room(room) = self {
            Some(room)
        } else {
            None
        }
    }

    pub(crate) fn room_mut(&mut self) -> Option<&mut RoomVideo> {
        if let Self::Room(room) = self {
            Some(room)
        } else {
            None
        }
    }

    pub(crate) fn into_room(self) -> Option<Box<RoomVideo>> {
        if let Self::Room(room) = self {
            Some(room)
        } else {
            None
        }
    }
}

impl From<Box<Video>> for VideoState {
    fn from(video: Box<Video>) -> Self {
        Self::Platform(video)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModeState {
    Intro(IntroState),
    Escape(Box<crate::production::escape_departure::State>),
    Played(Box<crate::production::played::State>),
    FrontEnd(Box<crate::production::played::front_end::Continuation>),
    Blackout(Box<crate::production::blackout::State>),
    CeresFlight(Box<crate::production::flight_admission::Continuation>),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum IntroState {
    Missiles(Box<crate::production::intro_missile_scope::State>),
    Rooms(Box<crate::production::played::intro_rooms::Scoped>),
    Flashback(Box<scenes::flashback::EncounterState>),
    Discovery(Box<scenes::discovery::state::DiscoveryState>),
    Script(Box<crate::production::played::intro::State>),
    Playback(scenes::playback::ScenePhase),
    Delivery(Box<crate::production::played::intro::Delivery>),
}
