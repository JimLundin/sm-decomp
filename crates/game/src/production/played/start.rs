use super::passage::Room;
use super::{Fault, State, arrival, frame};
use camera::{Camera, RememberedPosition, ViewPosition};
use data::assets::start::NewGame;
use render::Palettes;
use rooms::doors::Doors;
use types::{Pair, fixed};

impl State {
    pub fn new_game(
        begins: NewGameBegins<'_>,
        clock: &mut frame::State,
        quake: effects::quake::State,
        staging: Option<super::room_video::EnemyStaging>,
    ) -> Result<(Self, (hud::Room, types::Area), super::room_video::RoomVideo), Fault> {
        let NewGameBegins {
            start,
            loader,
            colours,
            hud,
            screens,
            energy,
            brightness,
        } = begins;
        let rooms = loader.rooms;
        let place = rooms.starts.station_start().ok_or(Fault::NewGame)?;
        let (arrival_state, handed_on) = scenes::arrival::a_new_game_begins(
            brightness,
            colours.target.clone(),
            &arrival::start(start, place),
        );
        let mut palettes = Palettes {
            current: colours.current,
            target: handed_on.goal.clone(),
        };
        let mut random = clock.random;
        let mut started = Started::load(
            &loader,
            Room::before_start(screens).ok_or(Fault::NewGame)?,
            &mut palettes,
            &mut random,
        )?;
        let samus = fresh(whole(handed_on.place), handed_on.facing, energy);
        started.room.entry.view.hud = crate::state::video::BgMode::TILED;
        let mut room_video = super::room_video::RoomVideo::default();
        let enemy_tiles = started
            .uploads
            .and_then(|destination| {
                crate::production::room_loading::version(&rooms.world, destination)
            })
            .ok_or(Fault::NewGame)?
            .starting_enemy_tiles
            .clone();
        room_video.offer_enemy_tiles(staging, enemy_tiles);
        let map = (started.map, started.room.area);
        clock.random = random;
        Ok((
            Self {
                blackout: None,
                play_time: ::save_files::NO_PLAY_TIME,
                clock_picture: super::clock_picture::ClockPicture::default(),
                shaft_sound: sound::RumbleSender::ready(sound::Sounds::Enabled),
                room_tiles: super::room_tiles::ShaftBackground::Pending,
                samus,
                camera: Camera::initialise(
                    ViewPosition(whole(handed_on.view)),
                    RememberedPosition(whole(handed_on.remembered)),
                ),
                exposure: camera::ExposureState::filled(ViewPosition(whole(handed_on.view))),
                health: player::health::State::start_of_play(energy),
                hud,
                progress: session::progress::Progress::default(),
                passage: super::passage::State {
                    doors: Doors::Play,
                    room: started.room,
                    station: handed_on.station,
                    map_room: map.0,
                },
                palette: palettes,
                station: super::station::State {
                    actors: started.actors,
                    vents: started.vents,
                    pad_and_cover: crate::production::shaft::GONE,
                    escape_shaft: None,
                    ridley: None,
                    ridley_clock: actors::actor::ActorClock::default(),
                    warning: None,
                    stage: actors::ceres::Stage::Calm,
                },
                quake,
                arrival: arrival::State::after_flight(arrival_state),
            },
            map,
            room_video,
        ))
    }
}

pub struct NewGameBegins<'a> {
    pub start: &'a NewGame,
    pub loader: StartContent<'a>,
    pub colours: Palettes,
    pub hud: hud::HudState,
    pub screens: [types::ScreenKind; tilemap::SCREEN_COUNT],
    pub energy: types::WholeEnergy,
    pub brightness: render::light::ScreenLight,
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
) -> player::State {
    player::State::appears(her, facing, energy)
}

pub(super) fn new_file_health(energy: u16) -> Result<player::health::State, Fault> {
    let energy = types::WholeEnergy::new(energy).ok_or(Fault::NewGame)?;
    Ok(player::health::State::start_of_play(energy))
}

#[derive(Clone, Copy)]
pub struct StartContent<'a> {
    pub content: &'a rooms::loader::LoaderContent,
    pub owner_sets: &'a render::OwnerSets,
    pub ceres_colours: &'a actors::ceres::PopulationColourSets,
    pub rooms: &'a crate::production::room_loading::Rooms,
}

struct Started {
    room: Room,
    map: hud::Room,
    uploads: Option<rooms::loader::RoomVersion>,
    actors: actors::ceres::StationActors,
    vents: Vec<actors::ceres::Vent>,
}

impl Started {
    fn load(
        content: &StartContent<'_>,
        mut room: Room,
        palette: &mut Palettes,
        random: &mut shared_random::RandomSequence,
    ) -> Result<Self, Fault> {
        let progress = session::progress::Progress::default();
        let mut map = hud::Room {
            cell: types::Pair { x: 0, y: 0 },
            blocks: types::Pair { x: 0, y: 0 },
        };
        let turn = rooms::loader::LoadTurn {
            load: rooms::loader::RoomLoad::Start {
                request: rooms::RoomLoadRequest::Named(rooms::NamedStart::StationStart),
                preface: rooms::landing_load::LoadPhase::Ready,
            },
            content: content.content,
            owner_sets: content.owner_sets,
            run: &progress,
            stage: actors::ceres::Stage::Calm,
        };
        let taken = super::passage::load(
            &turn,
            ((&mut room, &mut map), (palette, random)),
            content.ceres_colours,
            |_, _| Ok(()),
        )?;
        room.tileset = taken.uploads;
        let placed = taken.placed.ok_or(Fault::NewGame)?;
        Ok(Self {
            uploads: taken.version,
            room,
            map,
            actors: placed.actors,
            vents: placed.vents,
        })
    }
}
