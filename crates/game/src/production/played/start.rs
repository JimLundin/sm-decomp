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
        Self::start_at(
            StartRoom {
                loader,
                palettes: Palettes {
                    current: colours.current,
                    target: handed_on.goal.clone(),
                },
                hud,
                screens,
                energy,
                arrival: arrival_state,
                start: handed_on,
                load: rooms::RoomLoadRequest::Named(rooms::NamedStart::StationStart),
                progress: &session::progress::Progress::default(),
                play_time: ::save_files::NO_PLAY_TIME,
            },
            clock,
            quake,
            staging,
        )
    }

    fn start_at(
        initial: StartRoom<'_>,
        clock: &mut frame::State,
        quake: effects::quake::State,
        staging: Option<super::room_video::EnemyStaging>,
    ) -> Result<(Self, (hud::Room, types::Area), super::room_video::RoomVideo), Fault> {
        let StartRoom {
            loader,
            mut palettes,
            hud,
            screens,
            energy,
            arrival,
            start,
            load,
            progress,
            play_time,
        } = initial;
        let rooms = loader.rooms;
        let mut random = clock.random;
        let mut started = Started::load(
            &loader,
            Room::before_start(screens).ok_or(Fault::NewGame)?,
            (&mut palettes, &mut random),
            (load, progress),
        )?;
        let samus = fresh(whole(start.place), start.facing, energy);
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
                play_time,
                saved_clock_picture: super::clock_picture::ClockPicture::default(),
                shaft_sound: sound::RumbleSender::ready(sound::Sounds::Enabled),
                room_tiles: super::room_tiles::ShaftBackground::Pending,
                samus,
                camera: Camera::initialise(
                    ViewPosition(whole(start.view)),
                    RememberedPosition(whole(start.remembered)),
                ),
                exposure: camera::ExposureState::filled(ViewPosition(whole(start.view))),
                health: player::health::State::start_of_play(energy),
                hud,
                passage: super::passage::State {
                    doors: Doors::Play,
                    room: started.room,
                    station: start.station,
                    map_room: map.0,
                },
                palette: palettes,
                station: super::station::State {
                    actors: started.actors,
                    supplementary: started.supplementary,
                    vents: started.vents,
                    pad_and_cover: crate::production::shaft::GONE,
                    escape_shaft: None,
                    ridley: None,
                    ridley_clock: actors::clock::ActorClock::default(),
                    warning: None,
                    stage: actors::population::stage::Stage::Calm,
                },
                quake,
                arrival: arrival::State::after_flight(arrival),
            },
            map,
            room_video,
        ))
    }
}

struct StartRoom<'a> {
    loader: StartContent<'a>,
    palettes: Palettes,
    hud: hud::HudState,
    screens: [types::ScreenKind; tilemap::SCREEN_COUNT],
    energy: types::WholeEnergy,
    arrival: scenes::arrival::state::ArrivalState,
    start: scenes::arrival::NewGameStart,
    load: rooms::RoomLoadRequest,
    progress: &'a session::progress::Progress,
    play_time: types::PlayTime,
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
    pub ceres_colours: &'a actors::population::placing::PopulationColourSets,
    pub rooms: &'a crate::production::room_loading::Rooms,
}

struct Started {
    room: Room,
    map: hud::Room,
    uploads: Option<rooms::loader::RoomVersion>,
    actors: actors::population::roster::StationActors,
    supplementary: actors::SupplementaryActors,
    vents: Vec<actors::vent::Vent>,
}

impl Started {
    fn load(
        content: &StartContent<'_>,
        mut room: Room,
        (palette, random): (&mut Palettes, &mut shared_random::RandomSequence),
        (request, progress): (rooms::RoomLoadRequest, &session::progress::Progress),
    ) -> Result<Self, Fault> {
        let mut map = hud::Room {
            cell: types::Pair { x: 0, y: 0 },
            blocks: types::Pair { x: 0, y: 0 },
        };
        let turn = rooms::loader::LoadTurn {
            load: rooms::loader::RoomLoad::Start {
                request,
                preface: rooms::landing_load::LoadPhase::Ready,
            },
            content: content.content,
            owner_sets: content.owner_sets,
            run: progress,
        };
        let taken = super::passage::load(
            &turn,
            ((&mut room, &mut map), (palette, random)),
            (
                content.ceres_colours,
                actors::population::stage::Stage::Calm,
            ),
            |_, _| Ok(()),
        )?;
        room.tileset = taken.uploads;
        let placed = taken.placed.ok_or(Fault::NewGame)?;
        Ok(Self {
            uploads: taken.version,
            room,
            map,
            actors: placed.actors,
            supplementary: placed.supplementary,
            vents: placed.vents,
        })
    }
}

impl State {
    pub(in crate::production) fn saved_arrival(
        entry: scenes::arrival::SavedArrivalBegun,
        (content, progress): (&super::Content, &session::progress::Progress),
        (current, hud, energy): (render::Palette, hud::HudState, types::WholeEnergy),
        (clock, staging): (&mut frame::State, Option<super::room_video::EnemyStaging>),
    ) -> Result<(Self, super::room_video::RoomVideo), Fault> {
        let (state, _, video) = Self::start_at(
            StartRoom {
                loader: StartContent {
                    content: &content.loader,
                    owner_sets: &content.owner_sets,
                    ceres_colours: &content.ceres_colours,
                    rooms: &content.rooms,
                },
                palettes: Palettes {
                    current,
                    target: entry.start.goal.clone(),
                },
                hud,
                screens: [types::ScreenKind::Closed; tilemap::SCREEN_COUNT],
                energy,
                arrival: entry.state,
                start: entry.start,
                load: entry.station.load,
                progress,
                play_time: entry.run.run.profile.play_time,
            },
            clock,
            effects::quake::State {
                phase: effects::quake::QuakePhase(0),
                shake: None,
            },
            staging,
        )?;
        Ok((state, video))
    }
}
