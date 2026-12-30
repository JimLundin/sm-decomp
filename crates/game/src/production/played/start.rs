use super::{Fault, State, arrival, frame};
use camera::{Camera, RememberedPosition, ViewPosition};
use render::Palettes;
use rooms::doors::Doors;
use types::{Pair, fixed};

pub(in crate::production) struct StartedRoom {
    pub(in crate::production) room: State,
    pub(in crate::production) video: super::room_video::RoomVideo,
}

pub(in crate::production) struct SavedStart {
    pub(in crate::production) entry: scenes::arrival::SavedArrivalBegun,
    pub(in crate::production) current: render::Palette,
    pub(in crate::production) hud: hud::HudState,
    pub(in crate::production) energy: types::WholeEnergy,
    pub(in crate::production) staging: Option<super::room_video::EnemyStaging>,
}

pub(in crate::production) struct NewGame {
    pub arrival: crate::production::flight_admission::ArrivalCarry,
    pub brightness: render::light::ScreenLight,
}

impl State {
    pub(in crate::production) fn new_game(
        content: &super::Content,
        NewGame {
            arrival,
            brightness,
        }: NewGame,
        colours: Palettes,
        clock: &mut frame::State,
    ) -> Result<StartedRoom, Fault> {
        let scenes::arrival::NewGameBegun {
            state: arrival_state,
            start: handed_on,
        } = scenes::arrival::new_game_begins(brightness, colours.target.clone(), &content.start);
        Self::start_at(
            StartRoom {
                palettes: Palettes {
                    current: colours.current,
                    target: handed_on.goal.clone(),
                },
                hud: hud::HudState::before_new_file(),
                energy: arrival.health.energy.whole,
                arrival: arrival_state,
                start: handed_on,
                destination: types::NamedStart::StationStart,
                play_time: arrival.play_time,
                quake: arrival.quake,
                staging: arrival.enemy_staging,
            },
            clock,
            content,
            &session::progress::Progress::default(),
        )
    }

    fn start_at(
        initial: StartRoom,
        clock: &mut frame::State,
        content: &super::Content,
        progress: &session::progress::Progress,
    ) -> Result<StartedRoom, Fault> {
        let mut started = load_start(content, progress, &initial, clock.random)?;
        started
            .room
            .entry
            .show_hud(crate::state::video::BgMode::TILED);
        let room_video = staged_video(content, &started, initial.staging)?;
        clock.reseed(started.arrival.random);
        Ok(StartedRoom {
            room: Self::from_start(initial, started),
            video: room_video,
        })
    }

    fn from_start(initial: StartRoom, started: super::passage::LoadedRoom) -> Self {
        let StartRoom {
            hud,
            energy,
            arrival,
            start,
            play_time,
            quake,
            ..
        } = initial;
        let samus = fresh(whole(start.place), start.facing, energy);
        Self {
            blackout: None,
            play_time,
            sender: sound::SenderCheckpoint::new(sound::OfferCurrent::ENABLED),
            room_tiles: super::ShaftBackground::Pending,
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
                map_room: started.map,
            },
            palette: started.arrival.palettes,
            station: calm_station(started.placing),
            quake,
            arrival: arrival::State::after_flight(arrival),
        }
    }
}

impl frame::State {
    const fn reseed(&mut self, random: shared_random::RandomSequence) {
        self.random = random;
    }
}

fn calm_station(placed: actors::PopulationPlacement) -> super::station::State {
    super::station::State {
        actors: placed.actors,
        supplementary: placed.supplementary,
        pad_cover: crate::production::shaft::GONE,
        escape_shaft: None,
        stage: actors::population::stage::Stage::Calm,
    }
}

fn load_start(
    content: &super::Content,
    progress: &session::progress::Progress,
    initial: &StartRoom,
    random: shared_random::RandomSequence,
) -> Result<super::passage::LoadedRoom, Fault> {
    let turn = rooms::loader::LoadTurn {
        load: rooms::loader::RoomLoad::Start {
            request: rooms::RoomLoadRequest::Named(initial.destination),
            preface: rooms::landing_load::LoadPhase::Ready,
        },
        content: &content.loader,
        owner_sets: &content.owner_sets,
        run: progress,
    };
    super::passage::load(
        &turn,
        super::passage::Leaving::default(),
        super::passage::Carry {
            palettes: initial.palettes.clone(),
            random,
        },
        super::passage::Placing {
            ceres_colours: &content.ceres_colours,
            door_program: &content.door_program,
            stage: actors::population::stage::Stage::Calm,
        },
    )
}

fn staged_video(
    content: &super::Content,
    started: &super::passage::LoadedRoom,
    staging: Option<super::room_video::EnemyStaging>,
) -> Result<super::room_video::RoomVideo, Fault> {
    let mut room_video = super::room_video::RoomVideo::default();
    let enemy_tiles =
        crate::production::room_loading::version(&content.rooms.world, started.arrival.destination)
            .ok_or(Fault::NewGame)?
            .starting_enemy_tiles
            .clone();
    room_video.offer_enemy_tiles(staging, enemy_tiles);
    Ok(room_video)
}

struct StartRoom {
    palettes: Palettes,
    hud: hud::HudState,
    energy: types::WholeEnergy,
    arrival: scenes::arrival::state::ArrivalState,
    start: scenes::arrival::NewGameStart,
    destination: types::NamedStart,
    play_time: types::PlayTime,
    quake: effects::quake::State,
    staging: Option<super::room_video::EnemyStaging>,
}

fn whole(place: Pair<types::Px>) -> Pair<types::Fixed> {
    Pair {
        x: fixed(place.x, 0),
        y: fixed(place.y, 0),
    }
}

pub(super) fn fresh(
    samus: types::Position,
    facing: types::Facing,
    energy: types::WholeEnergy,
) -> player::State {
    player::State::appears(samus, facing, energy)
}

pub(super) fn new_file_health(energy: u16) -> Result<player::health::State, Fault> {
    let whole_energy = types::WholeEnergy::new(energy).ok_or(Fault::NewGame)?;
    Ok(player::health::State::start_of_play(whole_energy))
}

impl State {
    pub(in crate::production) fn saved_arrival(
        saved: SavedStart,
        content: &super::Content,
        progress: &session::progress::Progress,
        clock: &mut frame::State,
    ) -> Result<StartedRoom, Fault> {
        let SavedStart {
            entry,
            current,
            hud,
            energy,
            staging,
        } = saved;
        Self::start_at(
            StartRoom {
                palettes: Palettes {
                    current,
                    target: entry.start.goal.clone(),
                },
                hud,
                energy,
                arrival: entry.state,
                start: entry.start,
                destination: entry.station.destination,
                play_time: entry.run.run.profile.play_time,
                quake: super::quake::AT_ARRIVAL,
                staging,
            },
            clock,
            content,
            progress,
        )
    }
}
