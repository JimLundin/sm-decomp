use session::progress::Progress;
mod arrival;
mod ceres_doors;
mod colours;
mod contact;
#[cfg(test)]
mod declarations;
pub(crate) mod explosion;
mod fight_picture;
mod flight;
mod flyby_scope;
pub(crate) mod frame;
pub(crate) mod getaway;
mod health;
pub(crate) mod hud;
pub(crate) mod indexed;
pub(crate) mod intro;
pub mod lag_schedule;
mod passage;
pub(crate) mod platform;
mod play_time;
mod power_on;
mod quake;
#[cfg(test)]
mod return_fade;
mod return_timing;
mod ridley;
#[cfg(test)]
mod ridley_picture_slots;
pub(crate) mod ridley_ribs;
#[cfg(test)]
mod room_picture;
mod room_video;
pub(crate) mod rows;
pub(crate) mod samus;
mod samus_picture;
mod screens;
pub(crate) mod seed;
use super::shaft;
mod shaft_dust;
mod shaft_native;
#[cfg(test)]
mod shaft_restore;
mod shaft_sound;
mod start;
mod station;
mod steam;
mod warning;
pub(crate) mod witnesses;
mod zebes;

use super::compare::{CompareFault, Observation, compare};
use super::result::{Outcome, at};
use super::{
    Sources, appearance, camera, data_failure, health_tail, movement, ordinary, read_lock,
};
use crate::source;
use game::production::blackout::ReadyForBlank;
use game::production::{Production, played};
use game::{ModeState, VideoState};
use oracle_record::FrameRecord;
use platform::{
    Controller, fetch_under_way, fetching_contents, finished, music_reply, parity, polled,
    sounds_sent,
};
use rooms::doors::Doors;
use std::path::Path;

fn reference_rules(actors: &data::assets::actors::Actors) -> played::Rules {
    played::Rules {
        movement: player::movement::MovementRules::default(),
        appearance: player::appearance::AppearanceRules::VANILLA,
        camera: ::camera::Rules::REFERENCE,
        doors: rooms::doors::Rules::default(),
        health: player::health::HealthRules::REFERENCE,
        hud: ::hud::Rules::reference(),
        ceres: actors.population_rules(),
        arrival: scenes::arrival::Rules::REFERENCE,
    }
}

pub const SEED_HELD: &[&str] = &[
    "equipped items",
    "time running",
    "no periodic energy loss",
    "Ridley's hits taken, held at 0: her shots against him have no owner here (the game's 11 is under the 50 and 100 his rules read)",
    "ammunition, reserve tanks and energy capacity",
    "item select and cancel bindings",
    "her map collected",
    "liquid (none)",
    "sound queue occupancy",
    "the owners active at her stride: a cinematic and a boss",
    "her shot's charge, which no frame of play reads",
    "cinematic and elevator status",
    "the seed room's geometry and the boxes of its actors other than the Ceres doors",
    "the seed room's camera screens, size, scrollers and lead",
    "progress at room entry, carried by production and updated when the warning reports defeat",
    "Ceres station stage, but where Ridley's placing sets it",
    "the full cartridge battery for an ordinary room seed, with no save request",
    "from a new game's seed: the platform's counts of finished frames and the random number, which run on through the preparation",
    "the seed room's current and target palettes",
];

const ROOM_APPEARANCE: &str = "Ceres room turns: suit, grapple activity and special colour time";
const ROOM_CAMERA: &str = "Ceres room turns: stopped time and camera lead changes";

pub const BORROWED: &[&str] = &[
    ROOM_APPEARANCE,
    ROOM_CAMERA,
    "lag: whether each cut's frame of work finished",
    "lag: the return doorway darkening turn's completed-work interrupt site before frame publication",
    "lag: the interrupted escape-shaft population clear and its slot cursor",
    "lag: completed shaft background work during the interrupted contents fetch",
    "lag: the contents' fetch done on its first frame, within the slide",
    "lag: whether a frame of work begins, the last one's done, when the random number is drawn",
    "the random number through a passage, except the draws held from placing the room's vents to the end of that frame",
    "audio: whether a track waits in the queue of tracks as the frame of work begins",
    "audio: whether every sound request has been sent as the frame of work begins",
    "the beginning of the prepared room's final music service (R2 and C1's loading, T1's lag)",
    "the start ready: the frame a new game's start is made ready (R2 and C1's loading, T1's lag)",
];

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "status", content = "outcome", rename_all = "kebab-case")]
pub enum Stop {
    End,
    At(Outcome),
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Report {
    pub row: String,
    pub start: u64,
    pub held: u64,
    pub stop: Stop,
    pub seed_held: &'static [&'static str],
    pub borrowed: &'static [&'static str],
    pub masked: &'static [&'static str],
}

fn word(wram: &[u8], at: source::WramWord) -> Result<u16, Outcome> {
    at.read(wram).map_err(|_| data_failure(None, at.name))
}

fn seed_contents_failure(fault: played::Fault) -> Outcome {
    if fault == played::Fault::FamiliesDrawAtSeed {
        Outcome::Unsupported {
            cut: None,
            dependency: "played seed inside the contents work of a room whose families draw".into(),
        }
    } else {
        data_failure(
            None,
            &format!("seeded contents {}", crate::replay::failure_text(&fault)),
        )
    }
}

fn warning_vram(seed: &FrameRecord) -> Result<Vec<u16>, Outcome> {
    if seed.vram.len() != game::state::video::VRAM_WORDS {
        return Err(data_failure(None, "warning admitted drawing"));
    }
    Ok(seed.vram.to_vec())
}

pub(crate) fn open_rows<'a>(
    sources: &'a Sources,
    lock: &'a crate::lock::Lock,
    row: &str,
) -> Result<rows::Rows<'a>, Outcome> {
    rows::Rows::open(lock, lock_root(sources)?, &sources.cache, row)
}

fn lock_root(sources: &Sources) -> Result<&Path, Outcome> {
    sources
        .lock
        .ancestors()
        .nth(3)
        .ok_or_else(|| data_failure(None, "played lock path"))
}

pub fn play_scheduled(
    sources: &Sources,
    schedule: &lag_schedule::Schedule,
) -> Result<Report, Outcome> {
    let lock = read_lock(sources)?;
    let mut rows = open_rows(sources, &lock, lag_schedule::ROW)?;
    rows.use_lag_schedule(schedule);
    power_on::play(
        &mut rows,
        &sources.rom,
        lag_schedule::ROW,
        0..=lag_schedule::LAST,
    )
}

pub fn play(sources: &Sources, row: &str, start: u64, end: u64) -> Result<Report, Outcome> {
    let lock = read_lock(sources)?;
    let mut rows = open_rows(sources, &lock, row)?;
    let id = crate::lock::RowId(row.to_owned());
    if let Some(listed) = lock.row(&id)
        && listed.start == crate::lock::Start::PowerOn
    {
        return power_on::play(&mut rows, &sources.rom, row, start..=end);
    }
    let seed = rows.record(start)?;
    if super::zebes::starts(&seed).map_err(|outcome| at(start, outcome))? {
        return zebes::play(
            &mut rows,
            &sources.rom,
            row,
            rows::SeededCuts {
                seed,
                cuts: start..=end,
            },
        );
    }
    if explosion::shaft_starts(&seed)? {
        return explosion::play(&mut rows, &sources.rom, seed, (row, start, end));
    }
    if let Some(before) = start.checked_sub(1)
        && super::explosion::pending(&seed)?
        && super::explosion::enters_from(&rows.record(before)?)?
    {
        return explosion::play(&mut rows, &sources.rom, seed, (row, start, end));
    }
    if flight::starts(&seed.wram).map_err(|outcome| at(start, outcome))? {
        return flight::play(&mut rows, &sources.rom, &seed, (row, start, end));
    }
    if let Some(part) = intro::starts(&seed.wram).map_err(|outcome| at(start, outcome))? {
        return intro::play(
            &mut rows,
            &sources.rom,
            part,
            intro::Origin {
                row,
                span: start..=end,
                seed,
            },
        );
    }
    let movement = movement::Content::load(&sources.rom)?;
    let content = ordinary::Content {
        appearance: appearance::Content::from_rom(&movement.rom)?,
        movement,
    };
    let report = |held, stop| Report {
        row: row.to_owned(),
        start,
        held,
        stop,
        seed_held: SEED_HELD,
        borrowed: BORROWED,
        masked: &[],
    };
    let witnesses = rows.witnesses()?;
    let mut run = match Run::from_record(&seed, &content, &witnesses) {
        Ok(run) => run,
        Err(outcome) => return Ok(report(0, Stop::At(at(start, outcome)))),
    };
    if witnesses.health_tail.intersects(row, start, end) {
        run.health_tail = Some(witnesses.health_tail.load(&sources.native)?);
    }
    let map = &witnesses.early_map;
    if map.window.row == row && start < map.window.last && end >= map.window.first {
        let window = super::index::Window {
            row,
            origin: map.window.first.saturating_sub(1),
            cuts: map.window.first..=map.window.last,
        };
        run.early_map = Some(std::rc::Rc::new(
            super::early_map::Expectations::for_played(&map.expected, &window, sources, &content)?,
        ));
    }
    let controller = match seed_controller(&seed) {
        Ok(controller) => controller,
        Err(outcome) => return Ok(report(0, Stop::At(at(start, outcome)))),
    };
    let mut battery = if run.view()?.state.arrival.preparing() {
        None
    } else {
        match seed::Battery::load(&seed, content.movement.assets.save.clone()) {
            Ok(battery) => Some(battery),
            Err(outcome) => return Ok(report(0, Stop::At(at(start, outcome)))),
        }
    };
    let (held, stop) = run.through_observing(
        &mut rows,
        rows::Playback::new(seed, controller, start.saturating_add(1)..=end),
        |record, cut| {
            let Some(battery) = &mut battery else {
                return Ok(());
            };
            battery.held(record, cut)
        },
    )?;
    Ok(report(held, stop))
}

fn seed_controller(seed: &FrameRecord) -> Result<Controller, Outcome> {
    let controller = Controller::seeded(&seed.wram)?;
    if polled(seed) && seed.pad.0 != controller.held {
        return Err(data_failure(None, "played pad alignment"));
    }
    Ok(controller)
}

#[derive(Clone, Copy)]
pub(crate) struct Frame<'a> {
    witnesses: &'a witnesses::Witnesses,
    previous: &'a FrameRecord,
    current: &'a FrameRecord,
    cut: u64,
    doors_before: &'a Doors,
    passing: &'a played::passage::Passing,
    vent_draws: VentDraws,
    place: (&'a str, u64),
}

impl Frame<'_> {
    fn hud_settled(&self) -> bool {
        finished(self.current) || !fetch_under_way(self.doors_before)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum VentDraws {
    Unowned,
    Room,
}

#[derive(Clone)]
pub(crate) struct Run<'a> {
    production: Production,
    played: game::production::RoomAdmission,
    room: seed::Room,
    content: &'a ordinary::Content,
    hud: super::hud::Content,
    warning_picture: warning::Picture,
    picture_scope: PictureScope,
    #[cfg(test)]
    paired_gameplay: Option<shaft_native::indexed::paired::Witness>,
    health_tail: Option<std::rc::Rc<[health_tail::Expected]>>,
    early_map: Option<std::rc::Rc<super::early_map::Expectations>>,
    witnesses: &'a witnesses::Witnesses,
    return_timing: return_timing::ReturnTiming,
    cartridge_witness: Option<power_on::CartridgeWitness>,
    language: types::options::Language,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum PictureScope {
    #[default]
    Room,
    Fight(u8),
    ShaftActors,
}

struct RoomEntry {
    production: Production,
    played: game::production::RoomAdmission,
    room: seed::Room,
    warning_picture: warning::Picture,
    cartridge_witness: Option<power_on::CartridgeWitness>,
}

fn room_content(
    content: &ordinary::Content,
    hud: &super::hud::Content,
    language: types::options::Language,
    (area, opening_hud): (types::Area, game::content::OpeningHud),
) -> Result<game::production::RoomAdmission, Outcome> {
    let assets = &content.movement.assets;
    let played = played::Content::from_cartridge(
        assets,
        played::RoomIntake {
            samus_sources: content.movement.samus_sources.clone(),
            standing_sources: content.movement.standing_sources.clone(),
            movement: content.movement.movement.clone(),
            colour_groups: colours::groups(),
            hud: hud.pictures,
            map: hud.map_in(area)?.clone(),
            language,
            opening_hud,
            room_of: import::world::id,
        },
    )
    .map_err(|fault| {
        data_failure(
            None,
            &format!("room content {}", crate::replay::failure_text(&fault)),
        )
    })?;
    game::production::RoomAdmission::new(played, reference_rules(&assets.rooms.actors))
        .map_err(|fault| data_failure(None, &crate::replay::failure_text(&fault)))
}

enum Start<'a> {
    Room(&'a FrameRecord),
    Fight(&'a FrameRecord),
    Preparing(&'a FrameRecord, start::Arrival),
}

fn admit_room(
    origin: Start<'_>,
    content: &ordinary::Content,
    hud: &super::hud::Content,
    language: types::options::Language,
) -> Result<RoomEntry, Outcome> {
    let assets = &content.movement.assets;
    Ok(match origin {
        Start::Preparing(seed, arrival) => {
            let area = assets
                .rooms
                .starts
                .station_start()
                .and_then(|place| types::Area::try_from(place.key.area).ok())
                .ok_or_else(|| data_failure(None, "station start area"))?;
            let played = room_content(
                content,
                hud,
                language,
                (area, game::content::OpeningHud::Load),
            )?;
            let (production, room, witness) = arrival.admit(&seed.wram, &played)?;
            if room.map.1 != area {
                return Err(data_failure(None, "station start map"));
            }
            let picture =
                warning::Picture::new(&content.movement, warning::WarningPlane::Unadmitted)?;
            RoomEntry {
                production,
                played,
                room,
                warning_picture: picture,
                cartridge_witness: witness,
            }
        }
        Start::Room(seed) | Start::Fight(seed) => {
            let recorded = seed::room(seed, content, &assets.rooms.world)?;
            let played = room_content(
                content,
                hud,
                language,
                (recorded.0.map.1, game::content::OpeningHud::Omit),
            )?;
            let (room, (mut state, mut video, cartridge, clock, progress)) =
                Run::seeded(seed, content, recorded, &played)?;
            let picture = warning::Picture::at_entry(&origin, &content.movement, &mut video)?;
            if let Some(through) = room.seeded_inside_contents {
                state
                    .load_whole_at_seed(
                        (&mut video, clock, &progress),
                        through,
                        (&played, played.rules()),
                    )
                    .map_err(seed_contents_failure)?;
            }
            if let Start::Fight(seed) = origin {
                fight_picture::admit(&mut video.video, seed)?;
            }
            let production = played
                .admit((state, video, cartridge, clock, progress))
                .map_err(|fault| data_failure(None, &crate::replay::failure_text(&fault)))?;
            RoomEntry {
                production,
                played,
                room,
                warning_picture: picture,
                cartridge_witness: None,
            }
        }
    })
}

type RecordedCheck<'a> = dyn FnMut(&FrameRecord, u64) -> Result<(), Outcome> + 'a;
type ComparedCheck<'a, 'content> =
    dyn FnMut(&Run<'content>, u64, Vec<Observation>) -> Result<(), Outcome> + 'a;

enum CutCheck<'a, 'content> {
    None,
    Recorded(&'a mut RecordedCheck<'a>),
    Compared(&'a mut ComparedCheck<'a, 'content>),
}

impl<'content> CutCheck<'_, 'content> {
    fn recorded(&mut self, record: &FrameRecord, cut: u64) -> Result<(), Outcome> {
        match self {
            Self::Recorded(check) => check(record, cut),
            Self::Compared(_) | Self::None => Ok(()),
        }
    }

    fn compared(
        &mut self,
        run: &Run<'content>,
        cut: u64,
        fields: Vec<Observation>,
    ) -> Result<(), Outcome> {
        match self {
            Self::Compared(check) => check(run, cut, fields),
            Self::Recorded(_) | Self::None => Ok(()),
        }
    }
}

type RoomFrameResult = (Vec<Observation>, played::Outputs, Option<ReadyForBlank>);

struct Room<'a> {
    state: &'a played::State,
    clock: played::frame::State,
    video: &'a played::room_video::RoomVideo,
    progress: &'a Progress,
}

fn restored_production(live: &Production, cut: u64) -> Result<Production, Outcome> {
    let failure = || Outcome::CheckpointFailure { cut };
    let saved = live.save().map_err(|_| failure())?;
    let restored = live.restore_from(&saved).map_err(|_| failure())?;
    if &restored != live {
        return Err(failure());
    }
    Ok(restored)
}

fn room(production: &Production) -> Result<Room<'_>, Outcome> {
    let world = production.state();
    let (
        Some(ModeState::Played(state)),
        Some(VideoState::Room(video)),
        Some(clock),
        Some(progress),
    ) = (
        &world.mode,
        &world.video,
        world.frame_clock,
        &world.progress,
    )
    else {
        return Err(data_failure(None, "expected an admitted room"));
    };
    Ok(Room {
        state,
        clock,
        video,
        progress,
    })
}

impl<'a> Run<'a> {
    fn view(&self) -> Result<Room<'_>, Outcome> {
        room(&self.production)
    }

    #[cfg(test)]
    fn edit_room(&mut self, change: impl FnOnce(&mut game::production::RoomSnapshot)) {
        let mut snapshot =
            game::production::RoomAdmission::into_room(self.production.clone()).unwrap();
        change(&mut snapshot);
        self.production = self.played.admit(snapshot).unwrap();
    }

    fn decode_room(&self, cut: u64) -> Result<Production, Outcome> {
        restored_production(&self.production, cut)
    }

    fn restore_room(&self, cut: u64) -> Result<Self, Outcome> {
        Ok(Self {
            production: self.decode_room(cut)?,
            played: self.played.clone(),
            room: self.room.clone(),
            content: self.content,
            hud: self.hud.clone(),
            warning_picture: self.warning_picture.clone(),
            picture_scope: self.picture_scope,
            #[cfg(test)]
            paired_gameplay: None,
            health_tail: self.health_tail.clone(),
            early_map: self.early_map.clone(),
            witnesses: self.witnesses,
            return_timing: self.return_timing,
            cartridge_witness: self.cartridge_witness.clone(),
            language: self.language,
        })
    }

    fn for_case(
        seed: &FrameRecord,
        content: &'a ordinary::Content,
        case: &'a super::index::Case,
    ) -> Result<Self, Outcome> {
        let witnesses = witnesses::selected(case)?;
        if matches!(
            case.expectations.played,
            Some(super::index::PlayedWindow::FightPicture { .. })
        ) {
            Self::load(Start::Fight(seed), content, witnesses)
        } else {
            Self::from_record(seed, content, witnesses)
        }
    }

    fn from_record(
        seed: &FrameRecord,
        content: &'a ordinary::Content,
        witnesses: &'a witnesses::Witnesses,
    ) -> Result<Self, Outcome> {
        let arrival = arrival::seed(&seed.wram)?;
        let origin = if arrival.preparing() {
            Start::Preparing(
                seed,
                start::Arrival::Seed(start::arrival(&seed.wram)?, arrival.arrival.brightness),
            )
        } else {
            Start::Room(seed)
        };
        Self::load(origin, content, witnesses)
    }

    fn load(
        origin: Start<'_>,
        content: &'a ordinary::Content,
        witnesses: &'a witnesses::Witnesses,
    ) -> Result<Self, Outcome> {
        let assets = &content.movement.assets;
        let hud = super::hud::Content::from_screens(&assets.screens)?;
        let language = match &origin {
            Start::Preparing(_, arrival) => arrival.language()?,
            Start::Room(seed) | Start::Fight(seed) => seed::language(&seed.wram)?,
        };
        let entry = admit_room(origin, content, &hud, language)?;
        Ok(Self {
            production: entry.production,
            played: entry.played,
            room: entry.room,
            content,
            hud,
            warning_picture: entry.warning_picture,
            picture_scope: PictureScope::Room,
            #[cfg(test)]
            paired_gameplay: None,
            health_tail: None,
            early_map: None,
            witnesses,
            return_timing: return_timing::ReturnTiming::default(),
            cartridge_witness: entry.cartridge_witness,
            language,
        })
    }

    fn seeded(
        seed: &FrameRecord,
        content: &ordinary::Content,
        (mut room, mut seeded, progress): (seed::Room, played::passage::Room, Progress),
        admission: &game::production::RoomAdmission,
    ) -> Result<(seed::Room, game::production::RoomSnapshot), Outcome> {
        let rooms = &content.movement.assets.rooms;
        let (map_room, _) = room.map;
        let pending = seed::return_fetch(seed, &rooms.world)?;
        let (ceres_doors, owns_roster) = ceres_doors::seed_with_roster(
            &seed.wram,
            &seeded.enemies,
            pending.as_ref(),
            admission,
        )?;
        if owns_roster {
            seeded.enemies = Vec::new();
            room.inputs.geometry.set_enemies(Vec::new());
        }
        let mut room_video = played::room_video::RoomVideo::default();
        let station = station::seed(&seed.wram, ceres_doors, room.ceres, admission)?;
        if station.actors.ridley().is_some() {
            ridley_ribs::admit(&mut room_video.video, seed)?;
            ridley::flyby::admit(&mut room_video.video, seed)?;
        }
        seed::room_picture(seed, &mut room_video, &seeded, station.stage)?;
        let state = played::State {
            blackout: None,
            shaft_sound: shaft_sound::seed(&seed.wram)?,
            play_time: play_time::read(&seed.wram)?,
            saved_clock_picture: played::clock_picture::ClockPicture::default(),
            room_tiles: played::ShaftBackground::Pending,
            samus: samus::seed(&seed.wram, &content.appearance)?,
            camera: camera::seed(&seed.wram, &camera::Content)?,
            exposure: seed::room_exposure(&seed.wram)?,
            passage: played::passage::State {
                doors: match pending {
                    Some(seed) => Doors::Passing(seed.passage),
                    None => Doors::Play,
                },
                room: seeded,
                station: seed::station_selector(&seed.wram)?,
                map_room,
            },
            palette: colours::palette(&seed.wram)?,
            health: health_tail::decode(&seed.wram, None)?,
            hud: super::hud::decode_state(&seed.wram)?,
            station,
            quake: quake::seed(&seed.wram)?,
            arrival: arrival::seed(&seed.wram)?,
        };
        Ok((
            room,
            (
                state,
                Box::new(room_video),
                None,
                frame::seed(&seed.wram)?,
                progress,
            ),
        ))
    }

    fn through(
        &mut self,
        rows: &mut rows::Rows<'_>,
        playback: rows::Playback,
    ) -> Result<(u64, Stop), Outcome> {
        self.through_with(rows, playback, CutCheck::None)
    }

    fn through_observing(
        &mut self,
        rows: &mut rows::Rows<'_>,
        playback: rows::Playback,
        mut observe: impl FnMut(&FrameRecord, u64) -> Result<(), Outcome>,
    ) -> Result<(u64, Stop), Outcome> {
        self.through_with(rows, playback, CutCheck::Recorded(&mut observe))
    }

    fn witness_through(
        &mut self,
        rows: &mut rows::Rows<'_>,
        playback: rows::Playback,
        mut matched: impl FnMut(&Self, u64, Vec<Observation>) -> Result<(), Outcome>,
    ) -> Result<(u64, Stop), Outcome> {
        self.through_with(rows, playback, CutCheck::Compared(&mut matched))
    }

    fn through_with(
        &mut self,
        rows: &mut rows::Rows<'_>,
        rows::Playback {
            mut previous,
            mut controller,
            cuts,
        }: rows::Playback,
        mut check: CutCheck<'_, 'a>,
    ) -> Result<(u64, Stop), Outcome> {
        let mut held: u64 = 0;
        let end = *cuts.end();
        for cut in cuts {
            let current = rows.joined(cut, &previous)?;
            let (row, local) = rows.place(cut)?;
            let turn = rows::Turn {
                controller,
                previous: &previous,
                current: &current,
                cut,
                place: (&row, local),
            };
            let (fields, room_progress) = match self.compared_turn(rows, &turn, &mut check) {
                Ok(compared) => compared,
                Err(outcome) => return Ok((held, Stop::At(at(cut, outcome)))),
            };
            check.compared(self, cut, fields)?;
            rows.checked_checkpoint(cut.saturating_sub(1))?;
            held = held.saturating_add(1);
            let remaining = cut.saturating_add(1)..=end;
            let playback = |record| rows::Playback::new(record, controller, remaining);
            let current = match room_progress {
                Some(_) if cut < end => return self.finish_shaft(rows, playback(current), held),
                Some(_) | None => current,
            };
            controller = controller.read(&current);
            previous = current;
        }
        Ok((held, Stop::End))
    }

    fn compared_turn(
        &mut self,
        rows: &mut rows::Rows<'_>,
        turn: &rows::Turn<'_>,
        check: &mut CutCheck<'_, 'a>,
    ) -> Result<(Vec<Observation>, Option<ReadyForBlank>), Outcome> {
        let checkpoint = if rows.proving_checkpoints() || matches!(check, CutCheck::Compared(_)) {
            Some(self.restore_room(turn.cut.saturating_sub(1))?)
        } else {
            None
        };
        let direct = self.step_with_room_handoff(turn)?;
        let rows::Turn { current, cut, .. } = *turn;
        self.compare_departure_room(current, cut)?;
        self.compare_cartridge(current, cut)?;
        if let Some(restored) = checkpoint {
            self.compare_room_checkpoint(restored, turn, &direct)?;
        }
        let (fields, outputs, room_progress) = direct;
        #[cfg(test)]
        if fields.iter().any(|field| field.field == play_time::FIELD) {
            rows.clock_cuts.push(cut);
        }
        check.recorded(current, cut)?;
        rows.lag_work(
            cut,
            current,
            lag_schedule::ModelWork::CeresRoom {
                vram_transfers_serviced: outputs.serviced_vram.len(),
                room_load_requested: outputs.doors.load.is_some(),
                contents_steps: outputs.doors.contents.len(),
                doors_stepped: outputs.station.ceres_doors.len(),
                vents_live: self.view()?.state.station.actors.vents().count(),
            },
        );
        Ok((fields, room_progress))
    }

    fn compare_room_checkpoint(
        &self,
        mut restored: Self,
        turn: &rows::Turn<'_>,
        direct: &RoomFrameResult,
    ) -> Result<(), Outcome> {
        let failure = || Outcome::CheckpointFailure { cut: turn.cut };
        let replayed = restored
            .step_with_room_handoff(turn)
            .map_err(|_| failure())?;
        restored.compare_cartridge(turn.current, turn.cut)?;
        if replayed != *direct || !rows::Turn::same_room(&restored, self) {
            return Err(failure());
        }
        Ok(())
    }

    fn finish_shaft(
        &self,
        rows: &mut rows::Rows<'_>,
        rows::Playback {
            previous,
            controller,
            cuts,
        }: rows::Playback,
        held: u64,
    ) -> Result<(u64, Stop), Outcome> {
        let shaft = match self.carry_blackout(controller, *cuts.start()) {
            Ok(shaft) => shaft,
            Err(outcome) => return Ok((held, Stop::At(outcome))),
        };
        #[cfg(test)]
        let carried = if rows.proving_checkpoints() {
            Some(tests::restored_shaft(
                self,
                controller,
                &shaft.0,
                *cuts.start(),
            ))
        } else {
            None
        };
        let (more, stop) = explosion::through_admitted_shaft(
            shaft,
            (
                rows,
                super::landing_site::object_rom(self.content.movement.rom.lorom())?,
            ),
            (previous, cuts),
            #[cfg(test)]
            carried,
        )?;
        Ok((held.saturating_add(more), stop))
    }

    fn compare_cartridge(&self, record: &FrameRecord, cut: u64) -> Result<(), Outcome> {
        let Some(cartridge) = &self.production.state().cartridge else {
            return Ok(());
        };
        let witness = self
            .cartridge_witness
            .as_ref()
            .ok_or_else(|| data_failure(Some(cut), "played cartridge witness"))?;
        witness.compare((cartridge, &self.played.cartridge_format), (record, cut))?;
        power_on::compare_oam_dma(self.view()?.video.video.dma()[0], record, cut)
    }

    fn compare_departure_room(&self, record: &FrameRecord, cut: u64) -> Result<(), Outcome> {
        let live = room(&self.production)?;
        let Some(started) = self
            .production
            .state()
            .cartridge
            .as_deref()
            .and_then(game::production::played::front_end::Cartridge::started)
        else {
            return Ok(());
        };
        if live.state.blackout.is_none() {
            return Ok(());
        }
        explosion::carry::check_placement_and_maps(
            (live.state, live.progress),
            started,
            record,
            cut,
        )
    }

    fn carry_blackout(
        &self,
        controller: Controller,
        next: u64,
    ) -> Result<
        (
            game::production::Production,
            game::production::played::departure::Content,
        ),
        Outcome,
    > {
        let live = room(&self.production)?;
        let mut production = self.production.clone();
        let (locked_hud, hud_content) = live.state.locked_hud(
            &self.played,
            self.played.rules(),
            &hud::frame(&self.room.hud, controller),
        );
        let scene = live.state.blackout.as_ref().ok_or_else(|| {
            data_failure(Some(next), "live shaft departure lost the pending blackout")
        })?;
        let assets = explosion::live_content(
            (&self.content.movement.rom, &self.content.movement.assets),
            &self.played,
            self.played.cartridge_format.clone(),
            (hud_content, scene.ordinary().clone()),
        )?;
        let departure = assets.departure.clone();
        let checkpoint = || Outcome::CheckpointFailure { cut: next };
        let mut restored = self.decode_room(next)?;
        let enter = |runner: &mut game::production::Production, hud, content| {
            runner
                .enter_shaft(hud, content, played::departure::Rules::REFERENCE)
                .map_err(|fault| Outcome::Unsupported {
                    cut: Some(next),
                    dependency: shaft_dependency(&fault),
                })
        };
        enter(&mut production, locked_hud.clone(), assets.clone())?;
        enter(&mut restored, locked_hud, assets)?;
        if production != restored {
            return Err(checkpoint());
        }
        Ok((production, departure))
    }

    fn room_work(
        &mut self,
        turn: &rows::Turn<'_>,
        vent_draws: VentDraws,
    ) -> Result<played::passage::Passing, Outcome> {
        let rows::Turn {
            previous,
            current,
            place,
            ..
        } = *turn;
        let state = room(&self.production)?.state;
        let platform = self
            .return_timing
            .cut(state.passage.held(), &state.passage.doors, current);
        let doors = &state.passage.doors;
        let fetching = fetching_contents(doors);
        let native_contents = if fetching {
            return_timing::contents(place.0, current)
        } else {
            None
        };
        let contents = platform.contents_work(fetching.into(), native_contents);
        Ok(played::passage::Passing {
            timing: played::passage::Timing {
                work_begun: (finished(previous)
                    && !shaft_native::fetch_retires(&state.station, doors))
                .into(),
                work_done: contents.ready,
                publishes: platform.publishes,
                shaft_slide_latch: current.nmi().is_some().into(),
            },
            admitted: played::passage::Admitted {
                contents: contents.progress,
                enemy_tiles: platform::door_enemy_tiles(previous, current),
                shaft_background: platform::shaft_background(current, doors),
                shaft_raster: platform::shaft_raster(previous, current)?,
                room_hdma: platform::room_hdma(previous, current)?,
                audio: played::passage::PassageAudio {
                    shaft_reply: shaft_sound::reply(
                        self.witnesses.shaft()?.sound(place),
                        place.1,
                        current,
                    ),
                    sounds_sent: sounds_sent(&previous.wram)?.into(),
                    music: music_reply(&previous.wram)?,
                },
                random: if matches!(doors, Doors::Passing(_))
                    && vent_draws == VentDraws::Unowned
                    && state.station.escape_shaft.is_none()
                {
                    Some(frame::random(&previous.wram)?)
                } else {
                    None
                },
                start: arrival::start(previous, current)?,
            },
        })
    }

    fn step(&mut self, turn: &rows::Turn<'_>) -> Result<Vec<Observation>, Outcome> {
        self.step_with_outputs(turn).map(|(fields, _)| fields)
    }

    fn step_with_outputs(
        &mut self,
        turn: &rows::Turn<'_>,
    ) -> Result<(Vec<Observation>, played::Outputs), Outcome> {
        self.step_with_room_handoff(turn)
            .map(|(fields, outputs, _)| (fields, outputs))
    }

    #[cfg(test)]
    fn compare_paired(
        &mut self,
        turn: &rows::Turn<'_>,
        (frame, blackout): (played::Frame<'_>, Option<ReadyForBlank>),
        outputs: &played::Outputs,
    ) -> Result<(), Outcome> {
        let live = room(&self.production)?;
        if let Some(pair) = &mut self.paired_gameplay {
            pair.advance(
                turn.cut,
                (frame, self.language),
                (
                    live.state,
                    live.video,
                    live.clock,
                    live.progress,
                    outputs,
                    blackout,
                ),
            )?;
        }
        Ok(())
    }

    fn step_with_room_handoff(
        &mut self,
        turn: &rows::Turn<'_>,
    ) -> Result<RoomFrameResult, Outcome> {
        let rows::Turn {
            controller,
            previous,
            current,
            cut,
            place,
        } = *turn;
        let before = self.view()?.state;
        let preparing = before.arrival.preparing();
        if !preparing && polled(previous) {
            controller.check_poll(&previous.wram, cut)?;
        }
        let doors = before.passage.doors.clone();
        let final_room_work = matches!(
            &before.blackout,
            Some(scene) if scene.needs_final_room_work()
        ) && super::blackout::final_room_overrun(previous, current);
        if !preparing && doors == Doors::Play && !finished(current) && !final_room_work {
            return Err(Outcome::Unsupported {
                cut: None,
                dependency: "lag cut in play (T1)".into(),
            });
        }
        let inputs = self.room_inputs(turn, &doors)?;
        let vent_draws = if fetch_under_way(&doors)
            && !fetching_contents(&doors)
            && (before.station.actors.vents().next().is_some()
                || before.station.escape_shaft.is_some())
            && !finished(previous)
        {
            VentDraws::Room
        } else {
            VentDraws::Unowned
        };
        let previous_shown = before.hud.shown.energy;
        let passing = self.room_work(turn, vent_draws)?;
        let hud_frame = hud::frame(&self.room.hud, controller);
        let admitted = played::Frame {
            inputs: &inputs,
            passing: &passing,
            hud: &hud_frame,
        };
        let (outputs, room_progress) = self.advance_room(admitted, turn)?;
        #[cfg(test)]
        self.compare_paired(turn, (admitted, room_progress), &outputs)?;
        if self.production.state().cartridge.is_some()
            && arrival::handoff(previous, current)? != outputs.next_mode
        {
            return Err(Outcome::Difference {
                cut,
                field: "game-mode.active".into(),
            });
        }
        let frame = Frame {
            witnesses: self.witnesses,
            previous,
            current,
            cut,
            doors_before: &doors,
            passing: &passing,
            vent_draws,
            place,
        };
        let still_preparing = self.view()?.state.arrival.preparing();
        let (mut expected, mut actual) = if still_preparing {
            self.preparing_fields(current, place)?
        } else {
            self.compared(&frame, &outputs)?
        };
        if preparing && !still_preparing {
            let fresh = super::progress::decode(&current.wram)?;
            let same = |value| Observation::quantity("progress.fresh-file", i64::from(value));
            expected.push(same(true));
            actual.push(same(&fresh == self.view()?.progress));
        }
        self.compare_health_tail(&frame, &outputs, previous_shown)?;
        self.compare_ordinary_outputs(&frame, &outputs)?;
        self.compare_room_publications(&outputs, &frame, (&mut expected, &mut actual))?;
        Ok((expected, outputs, room_progress))
    }

    fn room_inputs(&self, turn: &rows::Turn<'_>, doors: &Doors) -> Result<played::Inputs, Outcome> {
        let rows::Turn {
            previous,
            current,
            controller,
            ..
        } = *turn;
        let mut camera = ordinary::camera_frame(&previous.wram, &current.wram)?;
        if matches!(doors, Doors::Passing(_)) {
            camera.lead_set = None;
        }
        let special_colour_time = super::appearance::activities(&previous.wram)?
            [player::appearance::Activity::SpecialColourTime];
        let appearance = super::appearance::suit_and_grapple(&previous.wram)?;
        let mut inputs = self.room.inputs.for_turn(appearance, camera);
        inputs.held = movement::pad(controller.held);
        inputs.pressed = movement::pad(controller.pressed);
        inputs.parity = parity(self.view()?.clock.finished_frames);
        inputs.activities[player::appearance::Activity::SpecialColourTime] = special_colour_time;
        Ok(inputs)
    }

    fn compare_health_tail(
        &self,
        frame: &Frame<'_>,
        outputs: &played::Outputs,
        previous_shown: u16,
    ) -> Result<(), Outcome> {
        if let Some(tape) = &self.health_tail
            && self.witnesses.health_tail.contains(frame.place)
        {
            let cut = frame.place.1;
            let observed = tape
                .iter()
                .find(|entry| entry.end_cut == cut)
                .ok_or_else(|| data_failure(Some(frame.cut), "played Health tail observation"))?;
            let health = outputs
                .health
                .ok_or_else(|| data_failure(Some(frame.cut), "played Health tail output"))?;
            let (expected_tail, actual_tail) =
                observed.played(self.view()?.state, health, previous_shown)?;
            compare(&expected_tail, &actual_tail)
                .map_err(|fault| comparison_failure(frame.cut, fault))?;
        }
        Ok(())
    }

    fn compare_ordinary_outputs(
        &self,
        frame: &Frame<'_>,
        outputs: &played::Outputs,
    ) -> Result<(), Outcome> {
        let live = room(&self.production)?;
        if self
            .witnesses
            .ordinary
            .iter()
            .any(|window| window.contains(frame.place))
        {
            let expected = ordinary::expected(&frame.current.wram, &self.content.appearance)?;
            let actual = ordinary::played_observations(
                live.state,
                &self.content.appearance,
                outputs.movement.as_ref(),
            )?;
            compare(&expected, &actual).map_err(|fault| comparison_failure(frame.cut, fault))?;
        }
        if let Some(map) = &self.early_map
            && self.witnesses.early_map.window.contains(frame.place)
        {
            let cut = frame.place.1;
            let position = outputs
                .early_map_position
                .ok_or_else(|| data_failure(Some(frame.cut), "played early Map position"))?;
            let expected = map.read(cut)?;
            let actual = map.played_actual(live.state, position, cut)?;
            compare(&expected.fields, &actual)
                .map_err(|fault| comparison_failure(frame.cut, fault))?;
        }
        Ok(())
    }

    fn compare_room_publications(
        &self,
        outputs: &played::Outputs,
        frame: &Frame<'_>,
        (expected, actual): (&mut Vec<Observation>, &mut Vec<Observation>),
    ) -> Result<(), Outcome> {
        let live = room(&self.production)?;
        let Frame {
            current,
            place,
            cut,
            ..
        } = *frame;
        let front_end = self.witnesses.front_end()?;
        if let Some(published) = front_end.hud_publication(place) {
            let publication = |value| Observation::quantity("hud.setup-publish", i64::from(value));
            expected.insert(0, publication(published));
            actual.push(publication(outputs.opening_hud.is_some()));
        }
        if front_end.hud_visible(place) {
            expected.extend(hud::video_observations(&current.vram)?);
            actual.extend(hud::video_observations(&live.video.video.memory.vram)?);
        }
        if let PictureScope::Fight(cursor) = self.picture_scope {
            let (native, model) = fight_picture::observations(
                frame.current,
                cursor,
                &live.video.video,
                outputs.station.attached_ridley_door.as_ref(),
            )?;
            expected.extend(native);
            actual.extend(model);
        }
        shaft_native::overlay_picture::compare(
            frame,
            (
                &live.state.station,
                &self.played.overlay_program,
                &outputs.station,
                live.state.arrival.preparing(),
            ),
            (expected, actual),
        )?;
        room_video::compare(live.video, &live.state.station, frame, (expected, actual))?;
        if let Some(scene) = &live.state.blackout {
            super::blackout::observe::live_scene(
                current,
                (scene.scene(), live.clock),
                &live.video.video,
                (expected, actual),
            )?;
        }
        shaft_dust::observations(self, frame, (expected, actual))?;
        ridley_ribs::compare(
            *frame,
            (live.state, &live.video.video),
            &outputs.serviced_vram,
            (expected, actual),
        )?;
        expected.push(play_time::observation(play_time::read(&current.wram)?));
        actual.push(play_time::observation(live.state.play_time));
        compare(expected, actual).map_err(|fault| comparison_failure(cut, fault))?;
        samus_picture::compare(
            frame,
            &live.video.video,
            outputs.samus_body.clone(),
            expected,
        )?;
        Ok(())
    }

    fn advance_room(
        &mut self,
        frame: played::Frame<'_>,
        turn: &rows::Turn<'_>,
    ) -> Result<(played::Outputs, Option<ReadyForBlank>), Outcome> {
        use game::production::{RoomCut, SceneFrame, SceneOutputs};
        let cut = turn.cut;
        let unsupported = |fault: game::production::ProductionFault| Outcome::Unsupported {
            cut: Some(cut),
            dependency: format!("played frame {}", crate::replay::failure_text(&fault)),
        };
        let before_blackout = self.view()?.state.blackout.is_none();
        let output = self
            .production
            .advance(
                SceneFrame::Played(RoomCut {
                    frame,
                    pictures: played::PictureSinks::ENCODE,
                    language: Some(self.language),
                })
                .into(),
            )
            .map_err(unsupported)?;
        let Some(SceneOutputs::Played(output)) = output.scene else {
            return Err(Outcome::CheckpointFailure { cut });
        };
        if before_blackout && let Some(scene) = &self.view()?.state.blackout {
            super::blackout::observe::check_entry(turn.previous, scene.ordinary(), cut)?;
        }
        Ok((output.room, output.blackout))
    }

    fn preparing_fields(
        &self,
        current: &FrameRecord,
        place: (&str, u64),
    ) -> Result<(Vec<Observation>, Vec<Observation>), Outcome> {
        let live = room(&self.production)?;
        let mut expected = arrival::expected(&current.wram, arrival::CountObservation::Omitted)?;
        expected.push(frame::random_observation(frame::random(&current.wram)?));
        let mut actual = arrival::actual(live.state.arrival);
        actual.push(frame::random_observation(live.clock.random));
        expected.extend(frame::expected(&current.wram)?);
        actual.extend(frame::actual(live.clock));
        if self.witnesses.front_end()?.hud_visible(place) {
            expected.extend(hud::parts(super::hud::expected(&current.wram, &self.hud)?));
            expected.extend(hud::countdown(super::hud::countdown_origin(&current.wram)?));
            actual.extend(hud::parts(super::hud::initial(&live.state.hud, &self.hud)?));
            actual.extend(hud::countdown(live.state.hud.countdown));
        }
        Ok((expected, actual))
    }

    fn expected(&self, frame: &Frame<'_>) -> Result<Vec<Observation>, Outcome> {
        let wram = &frame.current.wram;
        let finished = finished(frame.current);
        let mut fields = samus::expected(&frame.previous.wram, wram, &self.content.appearance)?;
        fields.extend(camera::expected(wram)?);
        let shaft_elevator = shaft_native::in_elevator(frame)?;
        let passing = !shaft_elevator && passage::passing(wram)?;
        fields.push(passage::observation(passing.into()));
        let load = platform::room_load_left(frame.current)?;
        if load.is_none()
            && ((finished && !passing) || frame.witnesses.shaft()?.actors(frame.place))
        {
            fields.push(frame::random_observation(frame::random(wram)?));
        }
        if finished {
            fields.extend(colours::observations(
                &colours::palette(wram)?,
                load,
                colours::Cut::Finished,
            ));
        }
        if finished && load.is_none() {
            self.expected_station(wram, &mut fields)?;
        }
        fields.extend(shaft::expected(wram, shaft_elevator.into())?);
        fields.extend(health::parts(&health_tail::decode(wram, None)?));
        if frame.hud_settled() {
            fields.extend(hud::settled(super::hud::expected(wram, &self.hud)?, load));
            fields.extend(hud::countdown(super::hud::countdown_origin(wram)?));
        }
        fields.extend(frame::expected(wram)?);
        if !shaft_elevator {
            fields.extend(arrival::expected(
                wram,
                arrival::counted(self.view()?.state.arrival),
            )?);
        }
        Ok(fields)
    }

    fn actual(&self, frame: &Frame<'_>) -> Result<Vec<Observation>, Outcome> {
        let live = room(&self.production)?;
        let state = live.state;
        let current = frame.current;
        let load = platform::room_load_left(current)?;
        let mut fields = samus::actual(&state.samus, &self.content.appearance)?;
        fields.extend(camera::initial(&state.camera));
        fields.push(passage::observation(
            matches!(state.passage.doors, Doors::Passing(_)).into(),
        ));
        fields.push(frame::random_observation(live.clock.random));
        if finished(current) {
            fields.extend(colours::observations(
                &state.palette,
                load,
                colours::Cut::Finished,
            ));
        }
        if finished(current) && load.is_none() {
            self.actual_station(state, &mut fields)?;
        }
        fields.extend(shaft::actual(
            &state.station.pad_and_cover,
            &self.played.pad_program,
        )?);
        fields.extend(health::parts(&state.health));
        if frame.hud_settled() {
            fields.extend(hud::settled(
                super::hud::initial(&state.hud, &self.hud)?,
                load,
            ));
            fields.extend(hud::countdown(state.hud.countdown));
        }
        fields.extend(frame::actual(live.clock));
        fields.extend(arrival::actual(state.arrival));
        Ok(fields)
    }

    fn expected_station(&self, wram: &[u8], fields: &mut Vec<Observation>) -> Result<(), Outcome> {
        fields.extend(ceres_doors::expected(wram)?);
        if !Self::retiring_return(self.view()?.state) {
            fields.extend(ridley::expected(wram, &self.played.ridley)?);
        }
        fields.push(steam::expected(wram)?);
        Ok(())
    }

    fn actual_station(
        &self,
        state: &played::State,
        fields: &mut Vec<Observation>,
    ) -> Result<(), Outcome> {
        let station = &state.station;
        fields.extend(ceres_doors::actual(station, &self.played.door_program)?);
        if !Self::retiring_return(state) {
            fields.extend(ridley::actual(station, &self.played.ridley));
        }
        fields.push(steam::station(station, &self.played.vent_content.programs)?);
        Ok(())
    }

    fn retiring_return(state: &played::State) -> bool {
        state.passage.held() == Some(data::assets::world::doorways::RIDLEY_TO_ESCAPE_58)
            && matches!(
                state.passage.doors,
                Doors::Passing(rooms::doors::Passage {
                    phase: rooms::doors::Phase::Arriving { .. },
                    ..
                })
            )
    }

    fn compared(
        &mut self,
        frame: &Frame<'_>,
        outputs: &played::Outputs,
    ) -> Result<(Vec<Observation>, Vec<Observation>), Outcome> {
        let live = room(&self.production)?;
        let Frame {
            previous, current, ..
        } = *frame;
        let mut expected = self.expected(frame)?;
        let mut actual = self.actual(frame)?;
        self.population_fields(frame, (&mut expected, &mut actual))?;
        if frame.witnesses.shaft()?.actors(frame.place) {
            let loading = platform::room_load_left(current)?.is_some();
            let outside =
                |observed: &Observation| !loading || observed.field != shaft_native::PLACED;
            expected.extend(shaft_native::expected(frame)?.into_iter().filter(outside));
            actual.extend(
                shaft_native::actual(live.state, Some(outputs))?
                    .into_iter()
                    .filter(outside),
            );
        }
        if let Some(hud) = &outputs.hud {
            expected.push(hud::expiry_expected(&current.wram)?);
            actual.push(hud::expiry_actual(hud.countdown.expiry));
        }
        if outputs.hud.is_some()
            && (live.state.station.actors.vents().next().is_some()
                || live.state.station.escape_shaft.is_some())
        {
            expected.insert(0, steam::expected_hit(&previous.wram, &current.wram)?);
            actual.push(steam::actual_hit(outputs.station.steam_hit));
        }
        if finished(current) {
            self.ridley_fields(frame, outputs, (&mut expected, &mut actual))?;
            expected.extend(quake::expected(
                previous,
                current,
                quake::FrontLayer::for_outputs(outputs),
            )?);
            actual.extend(quake::actual(self.view()?.state, outputs.quake));
        }
        if finished(current)
            && frame.vent_draws == VentDraws::Room
            && !frame.witnesses.shaft()?.actors(frame.place)
            && passage::passing(&current.wram)?
            && platform::room_load_left(current)?.is_none()
        {
            expected.push(frame::random_observation(frame::random(&current.wram)?));
        }
        self.warning_fields(frame, outputs, (&mut expected, &mut actual))?;
        Ok((expected, actual))
    }

    fn ridley_fields(
        &self,
        frame: &Frame<'_>,
        outputs: &played::Outputs,
        (expected, actual): (&mut Vec<Observation>, &mut Vec<Observation>),
    ) -> Result<(), Outcome> {
        let live = room(&self.production)?;
        let Frame {
            previous, current, ..
        } = *frame;
        if expected
            .iter()
            .any(|field| field.field == "ridley.tail.pace")
        {
            expected.push(contact::expected(
                "ridley.tail.hit",
                &previous.wram,
                &current.wram,
            )?);
        }
        if expected.iter().any(|field| field.field == "ridley.phase") {
            expected.extend(ridley::expected_sounds(previous, current)?);
            actual.extend(ridley::sounds(outputs.station.ridley.as_ref()));
        }
        if !Self::retiring_return(live.state) {
            expected.extend(ridley::retreat::expected(current)?);
            expected.extend(ridley::flyby::expected(previous, current)?);
        }
        if live.state.station.actors.warning().is_some() {
            actual.push(contact::actual("ridley.tail.hit", None));
        }
        let Some(run) = &outputs.station.ridley else {
            return Ok(());
        };
        actual.extend(ridley::retreat::actual(live.state, Some(run)));
        if let Some(effects) = run.getaway {
            actual.extend(ridley::flyby::actual(
                live.state,
                &live.video.video,
                effects,
            )?);
        }
        actual.push(contact::actual("ridley.tail.hit", run.hit));
        if let Some(places) = &run.tail_places {
            actual.extend(ridley::places(places));
        }
        Ok(())
    }

    fn population_fields(
        &self,
        frame: &Frame<'_>,
        (expected, actual): (&mut Vec<Observation>, &mut Vec<Observation>),
    ) -> Result<(), Outcome> {
        let live = room(&self.production)?;
        let current = frame.current;
        if matches!(
            frame.place,
            ("chain-any-0001-DF45", 0 | 325) | ("chain-any-0005-E06B", 179)
        ) {
            expected.push(super::shaft_entry::expected_haze(current)?);
            actual.push(super::shaft_entry::haze_field(
                live.state.passage.room.entry.haze,
            )?);
        }
        let load = platform::room_load_left(current)?;
        let retiring_return = Self::retiring_return(live.state) && load.is_none();
        if retiring_return && !finished(current) {
            expected.extend(ceres_doors::expected(&current.wram)?);
            actual.extend(ceres_doors::actual(
                &live.state.station,
                &self.played.door_program,
            )?);
        }
        if retiring_return {
            expected.push(ridley::placement(&current.wram)?);
            actual.push(ridley::placed(live.state.station.actors.last_ridley()));
        }
        let shaft = frame.witnesses.shaft()?;
        if !shaft.entry.contains(frame.place) {
            return Ok(());
        }
        expected.extend(super::shaft_entry::expected(current)?);
        let room = &live.state.passage.room;
        actual.extend(super::shaft_entry::fields(
            &room.entry,
            &room.blocks.cells,
            &self.played.loader.slope_shapes,
        )?);
        platform::compare_shaft_background(
            &shaft.background,
            (live.state.room_tiles, &live.video.video),
            current,
            frame.place.1,
        )?;

        self.partial_shaft_fields(frame, load, (expected, actual))
    }

    fn partial_shaft_fields(
        &self,
        frame: &Frame<'_>,
        load: Option<platform::RoomLoadLeft>,
        (expected, actual): (&mut Vec<Observation>, &mut Vec<Observation>),
    ) -> Result<(), Outcome> {
        let live = room(&self.production)?;
        let current = frame.current;
        if finished(current) {
            return Ok(());
        }
        let observed = colours::observations(
            &colours::palette(&current.wram)?,
            load,
            colours::Cut::Partial,
        );
        let played = colours::observations(&live.state.palette, load, colours::Cut::Partial);
        if shaft_native::partial_palette(frame, self.played.rules().doors.fade_steps) {
            let [_, observed_goal] = observed;
            let [_, played_goal] = played;
            expected.push(observed_goal);
            actual.push(played_goal);
        } else {
            expected.extend(observed);
            actual.extend(played);
        }
        if load.is_none() {
            expected.extend(ceres_doors::expected(&current.wram)?);
            actual.extend(ceres_doors::actual(
                &live.state.station,
                &self.played.door_program,
            )?);
            expected.push(steam::expected(&current.wram)?);
            actual.push(steam::station(
                &live.state.station,
                &self.played.vent_content.programs,
            )?);
        }
        Ok(())
    }

    fn warning_fields(
        &mut self,
        frame: &Frame<'_>,
        outputs: &played::Outputs,
        (expected, actual): (&mut Vec<Observation>, &mut Vec<Observation>),
    ) -> Result<(), Outcome> {
        let live = room(&self.production)?;
        let warning_turn = matches!(
            frame.doors_before,
            Doors::Play
                | Doors::Passing(rooms::doors::Passage {
                    phase: rooms::doors::Phase::Quieting { .. },
                    ..
                })
        );
        if live.state.station.actors.warning().is_some() && finished(frame.current) && warning_turn
        {
            let (warning_expected, warning_actual) = self.warning_picture.checked(
                frame,
                (live.state, &live.video.video, live.progress),
                outputs,
            )?;
            expected.extend(warning_expected);
            actual.extend(warning_actual);
        }
        if live.state.station.actors.warning().is_some() {
            let (clock_expected, clock_actual) = self
                .warning_picture
                .clock(frame, &live.video.clock_picture)?;
            expected.extend(clock_expected);
            actual.extend(clock_actual);
        }
        Ok(())
    }
}

fn shaft_dependency(fault: &game::production::ShaftAdmissionFault) -> String {
    use game::production::ShaftAdmissionFault;
    match fault {
        ShaftAdmissionFault::Cartridge => {
            "live shaft departure needs the selected cartridge".into()
        }
        ShaftAdmissionFault::Placement => {
            "live shaft departure needs Ceres placement and maps".into()
        }
        ShaftAdmissionFault::Shadows => {
            "live shaft departure needs the retained BG1 and BG2 shadows".into()
        }
        ShaftAdmissionFault::Transfer(fault) => format!(
            "live shaft departure {}",
            crate::replay::failure_text(fault)
        ),
        ShaftAdmissionFault::Admission(_) | ShaftAdmissionFault::Scope => format!(
            "live shaft departure {}",
            crate::replay::failure_text(fault)
        ),
    }
}

fn comparison_failure(cut: u64, fault: CompareFault) -> Outcome {
    match fault {
        CompareFault::Difference(field) => Outcome::Difference { cut, field },
        CompareFault::EmptyExpected => data_failure(Some(cut), "played comparison schema"),
        CompareFault::DuplicateField(field) => {
            data_failure(Some(cut), &format!("duplicate played field {field}"))
        }
        CompareFault::MissingActual(field) => {
            data_failure(Some(cut), &format!("missing played field {field}"))
        }
    }
}

#[cfg(test)]
mod saved_arrival;
#[cfg(test)]
pub(crate) mod tests;

#[cfg(test)]
pub(crate) fn authored_play() -> (
    played::State,
    played::frame::State,
    played::Content,
    played::Rules,
    game::production::played::Inputs,
    played::HudFrame,
) {
    let sources = tests::sources();
    let lock = read_lock(&sources).unwrap();
    let mut rows = open_rows(&sources, &lock, "chain-any-0009-DFD7").unwrap();
    let content = ordinary::Content {
        movement: movement::Content::load(&sources.rom).unwrap(),
        appearance: appearance::Content::load(&sources.rom).unwrap(),
    };
    let seed = rows.record(0).unwrap();
    let witnesses = witnesses::indexed().unwrap();
    let run = Run::from_record(&seed, &content, &witnesses).unwrap();
    let hud = hud::frame(&run.room.hud, seed_controller(&seed).unwrap());
    let live = run.view().unwrap();
    (
        live.state.clone(),
        live.clock,
        (*run.played).clone(),
        run.played.rules().clone(),
        run.room.inputs.at_seed(&seed.wram).unwrap(),
        hud,
    )
}
