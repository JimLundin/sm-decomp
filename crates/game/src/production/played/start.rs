use super::{Fault, State, arrival, frame, samus};
use data::assets::start::NewGame;
use rooms::doors::{Doors, Palette};
use types::{Pair, fixed};
use world_camera::{Camera, RememberedPosition, ViewPosition};

impl State {
    pub fn new_game(
        begins: NewGameBegins<'_>,
        energy: types::WholeEnergy,
        brightness: types::light::ScreenLight,
        mut frame: frame::State,
        quake: effects::quake::State,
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
        let (arrival_state, handed_on) = scenes::arrival::a_new_game_begins(
            brightness,
            types::Palette(colours.goal),
            &arrival::start(start),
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
        let samus = fresh(whole(handed_on.place), handed_on.facing, energy);
        started.room.entry.view.hud = crate::state::video::BgMode::TILED;
        let mut room_video = super::room_video::RoomVideo::default();
        room_video.offer_enemy_tiles(staging, started.enemy_tiles);
        let map = started.map;
        Ok((
            Self {
                room_video,
                play_time: types::save_files::NO_PLAY_TIME,
                clock_picture: super::clock_picture::ClockPicture::default(),
                shaft_sound: audio_transport::RumbleSender::ready(audio_transport::Sounds::Enabled),
                room_tiles: super::room_tiles::ShaftBackground::Pending,
                samus,
                camera: Camera::initialise(
                    ViewPosition(whole(handed_on.view)),
                    RememberedPosition(whole(handed_on.remembered)),
                ),
                health: samus_health::State::start_of_play(energy),
                hud,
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
                quake,
                frame,
                arrival: arrival::State::after_flight(arrival_state),
            },
            map,
        ))
    }
}

pub struct NewGameBegins<'a> {
    pub start: &'a NewGame,
    pub room: data::id::RoomId,
    pub rooms: &'a crate::production::room_loading::Rooms,
    pub run: crate::production::room_loading::Run<'a>,
    pub colours: Palette,
    pub hud: interface_hud::HudState,
    pub screens: [types::ScreenKind; tilemap::SCREEN_COUNT],
}

fn whole(place: Pair<types::Px>) -> Pair<types::Fixed> {
    Pair {
        x: fixed(place.x, 0),
        y: fixed(place.y, 0),
    }
}

pub(super) fn fresh(
    her: types::Position,
    facing: types::Facing,
    energy: types::WholeEnergy,
) -> samus::State {
    let made = samus_movement::Samus::appears(her, facing);
    samus::State {
        figure: samus_appearance::Figure {
            pose: made.samus.pose,
            sprite: types::Sprite::Plain,
        },
        last_draw_jump: made.last_draw,
        travelled: made.travelled,
        movement: made.samus,
        appearance: samus_appearance::AppearanceState::initialized(energy),
    }
}

pub(super) fn new_file_health(energy: u16) -> Result<samus_health::State, Fault> {
    let energy = types::WholeEnergy::new(energy).ok_or(Fault::NewGame)?;
    Ok(samus_health::State::start_of_play(energy))
}
