//! The first room of a fresh Ceres file, assembled by the same room owner used in play.

use super::{Fault, State, arrival, frame, samus};
use canonical::model::Model;
use data::assets::start::NewGame;
use types::{Pair, fixed};
use world_camera::{Camera, RememberedPosition, ViewPosition};
use world_doors::{Doors, Palette};

impl State {
    /// A new game begins as the flight hands on (screens-arrival `ANewGameBegins`): the arrival
    /// makes its State and hands on the start, and the start's room loads over world-doors' goal
    /// colours as they stand.
    ///
    /// `energy` is the whole energy Health carries from the intro and the flight, which her
    /// health starts at (samus-health `PlayStarts`); `brightness` the screen's brightness the
    /// flight hands on; `colours` world-doors' palette as it stands, the screen's colours and
    /// their goal (screens-arrival gap G2); `hud` the HUD as it stands until the status bar goes
    /// up.
    ///
    /// # Errors
    /// The new game's start or fresh energy cannot enter play, or its room can't load.
    pub fn new_game(
        begins: NewGameBegins<'_>,
        energy: types::WholeEnergy,
        brightness: types::brightness::Brightness,
        mut frame: frame::State,
        quake: world_quake::State,
        staging: Option<super::room_video::EnemyStaging>,
    ) -> Result<(Self, (interface_hud::Room, data::room::Area)), Fault> {
        let NewGameBegins {
            start,
            room,
            rooms,
            run,
            colours,
            hud,
            screens,
        } = begins;
        let (arrival_state, handed_on) = screens_arrival::a_new_game_begins(
            brightness,
            types::Palette(colours.goal),
            &arrival::start(start)?,
        );
        let mut started = crate::production::room_loading::start(
            room,
            run,
            rooms,
            &handed_on.goal.0,
            &screens,
            &mut frame.random,
        )
        .map_err(|_| Fault::NewGame)?;
        // Residual (#1064): game still makes her figure, the plain sprite around the pose
        // samus-movement makes; it is samus-appearance's.
        let samus = fresh(whole(handed_on.place), handed_on.facing, energy);
        // Residual (#995): game chooses the new game's HUD mode. The gameplay display uses
        // small tiles and keeps the HUD above the room.
        started.room.entry.view.hud = crate::state::video::BgMode::TILED;
        let mut room_video = super::room_video::RoomVideo::default();
        room_video.offer_enemy_tiles(staging, started.enemy_tiles);
        let map = started.map;
        Ok((
            Self {
                room_video,
                play_time: crate::production::played::play_time::ZERO,
                clock_picture: super::clock_picture::ClockPicture::default(),
                shaft_sound: super::shaft_sound::State::default(),
                room_tiles: super::room_tiles::ShaftBackground::Pending,
                samus,
                camera: Model(Camera::initialise(
                    ViewPosition(whole(handed_on.view)),
                    RememberedPosition(whole(handed_on.remembered)),
                )),
                health: Model(samus_health::State::start_of_play(energy)),
                hud: Model(hud),
                progress: run_progress::Progress::default(),
                passage: super::passage::State {
                    doors: Doors::Play,
                    awaiting_actors: false,
                    room: started.room,
                    station: handed_on.station,
                    map_room: map.0,
                },
                palette: Palette {
                    screen: colours.screen,
                    goal: started.goal,
                },
                station: super::station::State {
                    actors: super::station::listed(&started.actors),
                    cleared: 0,
                    vents: started.actors.vents,
                    pad_and_cover: crate::production::shaft::GONE,
                    escape_shaft: None,
                    ridley: None,
                    ridley_clock: enemy_interactions::actor::ActorClock::default(),
                    warning: None,
                    stage: boss_ceres_ridley::Stage::Calm,
                },
                quake: Model(quake),
                frame,
                arrival: arrival::State::after_flight(arrival_state),
            },
            map,
        ))
    }
}

/// What a new game begins from, besides the State the scenes before it carry.
pub struct NewGameBegins<'a> {
    /// The imported start.
    pub start: &'a NewGame,
    /// The start's room.
    pub room: data::id::RoomId,
    /// The rooms the start loads from.
    pub rooms: &'a crate::production::room_loading::Rooms,
    /// What the start's loading reads of the run.
    pub run: crate::production::room_loading::Run<'a>,
    /// World-doors' palette as it stands, the screen's colours and their goal: the replay reads
    /// it from the record until a producer hands it on (screens-arrival gap G2).
    pub colours: Palette,
    /// The HUD as it stands until the status bar goes up.
    pub hud: interface_hud::HudState,
    /// The blocks' 50 screens as memory holds them before the first room: a preset room keeps
    /// those past its own.
    pub screens: [types::ScreenKind; world_blocks::SCREEN_COUNT],
}

/// A place in whole pixels, with no fraction.
fn whole(place: Pair<types::Px>) -> Pair<types::Fixed> {
    Pair {
        x: fixed(place.x, 0),
        y: fixed(place.y, 0),
    }
}

/// Her State as she is created at `her` with `energy`, standing still facing `facing`
/// (samus-movement `NewlyCreated`; samus-appearance's initialization). The figure holds the
/// standing pose she is made in, in the plain sprite.
pub(super) fn fresh(
    her: types::Position,
    facing: types::Facing,
    energy: types::WholeEnergy,
) -> samus::State {
    let made = samus_movement::Samus::appears(her, facing);
    samus::State {
        figure: Model(samus_appearance::Figure {
            pose: made.samus.pose,
            sprite: types::Sprite::Plain,
        }),
        last_draw_jump: Model(made.last_draw),
        travelled: Model(made.travelled),
        movement: Model(made.samus),
        appearance: Model(samus_appearance::AppearanceState::initialized(energy)),
    }
}

/// Her health as a new file starts it (samus-health `PlayStarts`), from the file's energy.
pub(super) fn new_file_health(energy: u16) -> Result<samus_health::State, Fault> {
    let energy = types::WholeEnergy::new(energy).ok_or(Fault::NewGame)?;
    Ok(samus_health::State::start_of_play(energy))
}
