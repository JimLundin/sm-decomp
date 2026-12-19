use super::{Fault, State, arrival, frame};
use camera::{Camera, RememberedPosition, ViewPosition};
use render::Palettes;
use rooms::doors::Doors;
use types::{Pair, fixed};

impl State {
    pub(in crate::production) fn new_game(
        content: &super::Content,
        (arrival, brightness): (
            crate::production::flight_admission::ArrivalCarry,
            render::light::ScreenLight,
        ),
        colours: Palettes,
        clock: &mut frame::State,
    ) -> Result<(Self, super::room_video::RoomVideo), Fault> {
        let (arrival_state, handed_on) =
            scenes::arrival::a_new_game_begins(brightness, colours.target.clone(), &content.start);
        Self::start_at(
            StartRoom {
                content,
                palettes: Palettes {
                    current: colours.current,
                    target: handed_on.goal.clone(),
                },
                hud: hud::HudState::before_new_file(),
                screens: arrival.screens,
                energy: arrival.health.energy.whole,
                arrival: arrival_state,
                start: handed_on,
                destination: types::NamedStart::StationStart,
                progress: &session::progress::Progress::default(),
                play_time: arrival.play_time,
            },
            clock,
            arrival.quake,
            arrival.enemy_staging,
        )
    }

    fn start_at(
        initial: StartRoom<'_>,
        clock: &mut frame::State,
        quake: effects::quake::State,
        staging: Option<super::room_video::EnemyStaging>,
    ) -> Result<(Self, super::room_video::RoomVideo), Fault> {
        let StartRoom {
            content,
            palettes,
            hud,
            screens,
            energy,
            arrival,
            start,
            destination,
            progress,
            play_time,
        } = initial;
        let rooms = &content.rooms;
        let turn = rooms::loader::LoadTurn {
            load: rooms::loader::RoomLoad::Start {
                request: rooms::RoomLoadRequest::Named(destination),
                preface: rooms::landing_load::LoadPhase::Ready,
            },
            content: &content.loader,
            owner_sets: &content.owner_sets,
            run: progress,
        };
        let mut started = super::passage::load(
            &turn,
            (screens, crate::production::shaft_entry::View::default()),
            (&palettes, clock.random),
            (
                &content.ceres_colours,
                actors::population::stage::Stage::Calm,
            ),
        )?;
        let placed = super::passage::Placed::build(started.placing, &started.room.entry.view)?;
        let samus = fresh(whole(start.place), start.facing, energy);
        started.room.entry.view.hud = crate::state::video::BgMode::TILED;
        let mut room_video = super::room_video::RoomVideo::default();
        let enemy_tiles =
            crate::production::room_loading::version(&rooms.world, started.arrival.destination)
                .ok_or(Fault::NewGame)?
                .starting_enemy_tiles
                .clone();
        room_video.offer_enemy_tiles(staging, enemy_tiles);
        clock.random = started.arrival.random;
        Ok((
            Self {
                blackout: None,
                play_time,
                saved_clock_picture: super::clock_picture::ClockPicture::default(),
                shaft_sound: sound::RumbleSender::ready(sound::Sounds::Enabled),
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
                station: super::station::State {
                    actors: placed.actors,
                    supplementary: placed.supplementary,
                    vents: placed.vents,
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
            room_video,
        ))
    }
}

struct StartRoom<'a> {
    content: &'a super::Content,
    palettes: Palettes,
    hud: hud::HudState,
    screens: [types::ScreenKind; tilemap::SCREEN_COUNT],
    energy: types::WholeEnergy,
    arrival: scenes::arrival::state::ArrivalState,
    start: scenes::arrival::NewGameStart,
    destination: types::NamedStart,
    progress: &'a session::progress::Progress,
    play_time: types::PlayTime,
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

impl State {
    pub(in crate::production) fn saved_arrival(
        entry: scenes::arrival::SavedArrivalBegun,
        (content, progress): (&super::Content, &session::progress::Progress),
        (current, hud, energy): (render::Palette, hud::HudState, types::WholeEnergy),
        (clock, staging): (&mut frame::State, Option<super::room_video::EnemyStaging>),
    ) -> Result<(Self, super::room_video::RoomVideo), Fault> {
        Self::start_at(
            StartRoom {
                content,
                palettes: Palettes {
                    current,
                    target: entry.start.goal.clone(),
                },
                hud,
                screens: [types::ScreenKind::Closed; tilemap::SCREEN_COUNT],
                energy,
                arrival: entry.state,
                start: entry.start,
                destination: entry.station.destination,
                progress,
                play_time: entry.run.run.profile.play_time,
            },
            clock,
            super::quake::AT_ARRIVAL,
            staging,
        )
    }
}
