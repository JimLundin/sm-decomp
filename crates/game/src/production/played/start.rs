use super::{Fault, State, arrival, frame};
use crate::content::encounter::Sources;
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
        sources: Sources<'_>,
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
        } = scenes::arrival::new_game_begins(brightness, colours.target, &sources.content.start);
        Self::start_at(
            StartRoom {
                current: colours.current,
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
            sources,
            &session::progress::Progress::default(),
        )
    }

    fn start_at(
        initial: StartRoom,
        clock: &mut frame::State,
        sources: Sources<'_>,
        progress: &session::progress::Progress,
    ) -> Result<StartedRoom, Fault> {
        let visit = super::passage::Visit {
            rules: sources.rules,
            content: sources.content,
            progress,
            carry: rooms::loader::LoadCarry {
                palettes: Palettes {
                    current: initial.current.clone(),
                    target: initial.start.goal.clone(),
                },
                random: clock.random,
            },
        };
        let mut started = visit.load(
            rooms::loader::RoomLoad::Start {
                request: rooms::RoomLoadRequest::Named(initial.destination),
                preface: rooms::landing_load::LoadPhase::Ready,
            },
            super::passage::Leaving::default(),
            actors::population::stage::Stage::Calm,
        )?;
        started
            .room
            .entry
            .show_hud(crate::state::video::BgMode::TILED);
        let room_video = staged_video(sources.content, &started, initial.staging)?;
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
            station: calm_station(started.placing, started.warning_wait),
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

fn calm_station(
    placed: actors::PopulationPlacement,
    warning_wait: Option<actors::population::encounter::WarningWait>,
) -> super::station::State {
    super::station::State {
        actors: placed.actors,
        warning_wait,
        contacts: None,
        supplementary: placed.supplementary,
        pad_cover: crate::production::shaft::GONE,
        escape_shaft: None,
        stage: actors::population::stage::Stage::Calm,
    }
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
    current: render::Palette,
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
        sources: Sources<'_>,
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
                current,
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
            sources,
            progress,
        )
    }
}
