//! Complete clean model values carried by the production entries.

/// One writable owner for every selected model quantity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OwnedState {
    /// The continuous shaft and its departing cinematics.
    Escape(Box<crate::production::escape_departure::State>),
    /// Ceres shaft blackout, its live owners and suspended picture.
    Blackout(Box<crate::production::blackout::State>),
    /// Complete intro State and the displayed palette.
    Intro(Box<crate::production::played::intro::State>),
    /// The intro room join and its first-turn actors.
    IntroRooms(Box<crate::production::played::intro_rooms::Scoped>),
    /// The recorded pad and its current position in the scene.
    Playback(types::playback::ScenePhase),
    /// The whole cartridge and its pending operation.
    SaveFiles(Box<crate::production::save_files::State>),
    /// Both departing cinematics and their common game and loader owners.
    Departure(Box<crate::production::played::departure::Run>),
    /// Complete in-flight Landing Site load and live video.
    LandingSite(Box<crate::production::played::landing_site::Run>),
    /// Complete flight to Zebes and its receiving owners.
    Zebes(Box<crate::production::played::zebes::State>),
    /// Complete connected current owners and semantic continuation.
    Connected(Box<crate::production::connected::State>),
    /// Every actor, pending timer and background offset of the flashback encounter.
    Flashback(Box<types::flashback::EncounterState>),
    /// The egg, baby, particles and draw order of the discovery encounter.
    Discovery(Box<types::discovery::DiscoveryState>),
    /// Complete Health and qualified late consumer continuation.
    HealthTail(Box<crate::production::health_tail::State>),
    /// Motion, semantic pose and movement memory.
    Movement(samus_movement::Samus),
    /// Current Movement, Figure and audio transport at an ordinary opportunity.
    MovementTouchdown(Box<crate::production::movement_touchdown::State>),
    /// The complete audio transport between frames.
    Audio(Box<audio_transport::State>),
    /// Current power shots and late contact consumption.
    WeaponsContact(Box<weapons_projectiles::State>),
    /// Complete cinematic weapon State and pending drawing.
    IntroMissiles(Box<crate::production::intro_missile_scope::State>),
    /// Following view, remembered centre and height receipt.
    Camera(world_camera::Camera),
    /// Her animation, kept action, cannon delay and colour sequences.
    Appearance(samus_appearance::AppearanceState),
    /// Complete inventory, events and remembered locations/maps/stations.
    Progress(Box<run_progress::Progress>),
}
