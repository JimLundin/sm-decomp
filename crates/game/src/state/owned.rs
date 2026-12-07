#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OwnedState {
    Escape(Box<crate::production::escape_departure::State>),
    Blackout(Box<crate::production::blackout::State>),
    Intro(Box<crate::production::played::intro::State>),
    IntroRooms(Box<crate::production::played::intro_rooms::Scoped>),
    Playback(types::playback::ScenePhase),
    Departure(Box<crate::production::played::departure::Run>),
    LandingSite(Box<crate::production::played::landing_site::Run>),
    Zebes(Box<crate::production::played::zebes::Alone>),
    Flashback(Box<scenes::flashback::EncounterState>),
    Discovery(Box<types::discovery::DiscoveryState>),
    HealthTail(Box<crate::production::health_tail::State>),
    MovementTouchdown(Box<crate::production::movement_touchdown::State>),
    Audio(Box<sound::State>),
    WeaponsContact(Box<weapons_projectiles::State>),
    IntroMissiles(Box<crate::production::intro_missile_scope::State>),
    Systems {
        world: Box<crate::World>,
        selection: crate::production::Selection,
    },
    Progress(Box<session::progress::Progress>),
}
