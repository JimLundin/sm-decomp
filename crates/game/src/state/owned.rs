#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OwnedState {
    Escape(Box<crate::production::escape_departure::State>),
    Blackout(Box<crate::production::blackout::State>),
    Intro(Box<crate::production::played::intro::State>),
    IntroRooms(Box<crate::production::played::intro_rooms::Scoped>),
    Playback(types::playback::ScenePhase),
    Flashback(Box<scenes::flashback::EncounterState>),
    Discovery(Box<scenes::discovery::state::DiscoveryState>),
    MovementTouchdown(Box<crate::production::movement_touchdown::State>),
    Audio(Box<sound::State>),
    WeaponsContact(Box<projectiles::State>),
    IntroMissiles(Box<crate::production::intro_missile_scope::State>),
    Systems {
        world: Box<crate::State>,
        selection: crate::production::Selection,
    },
    Progress(Box<session::progress::Progress>),
}
