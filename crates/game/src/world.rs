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
    pub video: Option<Box<crate::state::video::Video>>,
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
    Playback(types::playback::ScenePhase),
    Delivery(Box<crate::production::played::intro::Delivery>),
}
