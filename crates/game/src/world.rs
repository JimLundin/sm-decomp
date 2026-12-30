use crate::production::played::front_end::{ClockedReport, FrameReport};
use flow::modes::OpeningMusicState;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct State<Opening> {
    pub movement: Option<player::movement::Samus>,
    pub figure: Option<player::appearance::Figure>,
    pub mode: Option<ModeState<Opening>>,
    pub appearance: Option<player::appearance::Appearance>,
    pub camera: Option<camera::Camera>,
    pub progress: Option<session::progress::Progress>,
    pub projectiles: Option<Box<projectiles::State>>,
    pub audio: Option<Box<sound::State>>,
    pub video: Option<VideoState>,
    pub cartridge: Option<Box<crate::production::played::front_end::Cartridge>>,
    pub frame_clock: Option<crate::production::played::frame::State>,
}

impl<Opening> State<Opening> {
    pub const fn start_clock(&mut self, clock: crate::production::played::frame::State) {
        self.frame_clock = Some(clock);
    }

    pub fn keep_clock(&mut self, ClockedReport { report, clock }: ClockedReport) -> FrameReport {
        self.frame_clock = clock;
        report
    }

    pub(crate) const fn hold_samus(
        &mut self,
        samus: crate::production::played::intro_rooms::SamusParts,
    ) {
        self.movement = Some(samus.movement);
        self.appearance = Some(samus.appearance);
        self.figure = Some(samus.figure);
    }

    pub(crate) const fn hold_camera(&mut self, camera: camera::Camera) {
        self.camera = Some(camera);
    }

    pub(crate) const fn hold_figure(&mut self, figure: player::appearance::Figure) {
        self.figure = Some(figure);
    }

    pub(crate) const fn hold_appearance(&mut self, appearance: player::appearance::Appearance) {
        self.appearance = Some(appearance);
    }

    pub fn keep_progress(&mut self, progress: session::progress::Progress) {
        self.progress = Some(progress);
    }
}

impl Default for State<OpeningMusicState> {
    fn default() -> Self {
        Self {
            movement: None,
            figure: None,
            mode: None,
            appearance: None,
            camera: None,
            progress: None,
            projectiles: None,
            audio: None,
            video: None,
            cartridge: None,
            frame_clock: None,
        }
    }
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
        match self {
            Self::Platform(video) => Some(video),
            Self::Room(..) => None,
        }
    }

    pub(crate) fn platform_mut(&mut self) -> Option<&mut Video> {
        match self {
            Self::Platform(video) => Some(video),
            Self::Room(..) => None,
        }
    }

    pub(crate) fn into_platform(self) -> Option<Box<Video>> {
        match self {
            Self::Platform(video) => Some(video),
            Self::Room(..) => None,
        }
    }

    pub(crate) fn room(&self) -> Option<&RoomVideo> {
        match self {
            Self::Room(room) => Some(room),
            Self::Platform(..) => None,
        }
    }

    pub(crate) fn room_mut(&mut self) -> Option<&mut RoomVideo> {
        match self {
            Self::Room(room) => Some(room),
            Self::Platform(..) => None,
        }
    }

    pub(crate) fn into_room(self) -> Option<Box<RoomVideo>> {
        match self {
            Self::Room(room) => Some(room),
            Self::Platform(..) => None,
        }
    }
}

impl From<Box<Video>> for VideoState {
    fn from(video: Box<Video>) -> Self {
        Self::Platform(video)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModeState<Opening> {
    Intro(IntroState<Opening>),
    Escape(Box<crate::production::escape_departure::State>),
    Played(Box<crate::production::played::State>),
    FrontEnd(Box<crate::production::played::front_end::Continuation<Opening>>),
    Blackout(Box<crate::production::blackout::State>),
    CeresFlight(Box<crate::production::flight_admission::Continuation<Opening>>),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum IntroState<Opening> {
    Missiles(Box<crate::production::intro_missile_scope::State>),
    Rooms(Box<crate::production::played::intro_rooms::Scoped>),
    Flashback(Box<scenes::flashback::EncounterState>),
    Discovery(Box<scenes::discovery::state::DiscoveryState>),
    Script(Box<crate::production::played::intro::Playback<Opening>>),
    Playback(scenes::playback::ScenePhase),
}
