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
mod frame;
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
mod shaft;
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
use super::result::Outcome;
use super::{
    Sources, appearance, camera, data_failure, health_tail, movement, ordinary, read_lock,
};
use crate::source;
use game::production::blackout::ReadyForBlank;
use game::production::played;
use game::production::played::front_end::Mode;
use oracle_record::FrameRecord;
use platform::{
    Controller, fetch_under_way, fetching_contents, finished, music_reply, parity, polled,
    sounds_sent,
};
use rooms::doors::Doors;
use std::path::Path;

fn reference_rules() -> played::Rules {
    played::Rules {
        movement: player::movement::MovementRules::default(),
        appearance: player::appearance::AppearanceRules::VANILLA,
        camera: ::camera::Rules::REFERENCE,
        doors: rooms::doors::Rules::default(),
        health: player::health::HealthRules::REFERENCE,
        hud: ::hud::Rules::reference(),
        ceres: actors::ceres::Rules::default(),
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
    "the owners active at her stride: a cinematic, a boss, special colour time",
    "her shot's charge, which no frame of play reads",
    "cinematic and elevator status",
    "the seed room's geometry and the boxes of its actors other than the Ceres doors",
    "the seed room's camera screens, size, scrollers and lead",
    "progress at room entry, carried by production and updated when the warning reports defeat",
    "Ceres station stage, but where Ridley's placing sets it",
    "the full cartridge battery for an ordinary room seed, with no save request",
    "from a new game's seed: the platform's counts of finished frames and the random number, which run on through the preparation",
];

pub const BORROWED: &[&str] = &[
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
    "the escape countdown's start: the timer set between two records, at the time the second holds, until the station's boss raises it",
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

fn at(cut: u64, outcome: Outcome) -> Outcome {
    match outcome {
        Outcome::Unsupported {
            cut: None,
            dependency,
        } => Outcome::Unsupported {
            cut: Some(cut),
            dependency,
        },
        Outcome::DataFailure { cut: None, source } => Outcome::DataFailure {
            cut: Some(cut),
            source,
        },
        other @ (Outcome::Pass
        | Outcome::Difference { .. }
        | Outcome::Unsupported { .. }
        | Outcome::DataFailure { .. }
        | Outcome::CheckpointFailure { .. }) => other,
    }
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
    let mut battery = if run.state.arrival.preparing() {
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
    state: played::State,
    clock: played::frame::State,
    room_video: Box<played::room_video::RoomVideo>,
    cartridge: Option<Box<played::front_end::Cartridge>>,
    progress: Progress,
    played: game::production::RoomAdmission,
    room: seed::Room,
    content: &'a ordinary::Content,
    hud: super::hud::Content,
    drawing: ridley::flyby::Drawing,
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum PictureScope {
    Room,
    Fight(u8),
    ShaftActors,
}

#[derive(Clone, Copy)]
enum Start<'a> {
    Room(&'a FrameRecord),
    Preparing(start::Preparing<'a>),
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

impl<'a> Run<'a> {
    fn decode_room(&self, cut: u64) -> Result<game::production::RoomSnapshot, Outcome> {
        let saved = self
            .played
            .save((
                &self.state,
                &self.room_video,
                self.cartridge.as_deref(),
                self.clock,
                &self.progress,
            ))
            .map_err(|_| Outcome::CheckpointFailure { cut })?;
        let (state, room_video, cartridge, clock, progress) = self
            .played
            .restore(&saved)
            .map_err(|_| Outcome::CheckpointFailure { cut })?;
        if state != self.state
            || room_video != self.room_video
            || cartridge != self.cartridge
            || clock != self.clock
            || progress != self.progress
        {
            return Err(Outcome::CheckpointFailure { cut });
        }
        Ok((state, room_video, cartridge, clock, progress))
    }

    fn restore_room(&self, cut: u64) -> Result<Self, Outcome> {
        let (state, room_video, cartridge, clock, progress) = self.decode_room(cut)?;
        Ok(Self {
            state,
            room_video,
            cartridge,
            clock,
            progress,
            played: self.played.clone(),
            room: self.room.clone(),
            content: self.content,
            hud: self.hud.clone(),
            drawing: self.drawing.clone(),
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
        Self::from_record(seed, content, witnesses::selected(case)?)
    }

    fn from_record(
        seed: &FrameRecord,
        content: &'a ordinary::Content,
        witnesses: &'a witnesses::Witnesses,
    ) -> Result<Self, Outcome> {
        let arrival = arrival::seed(&seed.wram)?;
        let origin = if arrival.preparing() {
            Start::Preparing(start::Preparing {
                brightness: arrival.arrival.brightness,
                frame: frame::seed(&seed.wram)?,
                carried: start::Carried::seed(&seed.wram)?,
                record: seed,
            })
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
        let rooms = &assets.rooms;
        let flyby = assets.ceres.flyby.clone();
        let (room, mut state, mut room_video, clock, progress) = match origin {
            Start::Preparing(preparing) => start::admit(preparing, assets)?,
            Start::Room(seed) => Self::seeded(seed, content, rooms)?,
        };
        let hud = super::hud::Content::from_screens(&assets.screens)?;
        let language = match origin {
            Start::Preparing(preparing) => preparing.carried.game.language,
            Start::Room(seed) => seed::language(&seed.wram)?,
        };
        let warning_art = &assets.ceres.warning;
        let drawing = match origin {
            Start::Preparing(..) => ridley::flyby::Drawing::unpublished(flyby),
            Start::Room(seed) => ridley::flyby::Drawing::new(flyby, seed),
        };
        let timer = assets.looks.clock.clone();
        let warning_seed = match origin {
            Start::Room(seed) if super::ridley_warning_native::is_warning_room(seed) => Some(seed),
            Start::Room(_) | Start::Preparing(..) => None,
        };
        if let Some(seed) = warning_seed {
            room_video.video.memory.vram = warning_vram(seed)?;
        }
        let warning_picture = warning::Picture::new(
            timer,
            Some(warning_art),
            if warning_seed.is_some() {
                warning::WarningPlane::Admitted
            } else {
                warning::WarningPlane::Unadmitted
            },
        );
        let played = played::Content::from_cartridge(
            assets,
            played::RoomIntake {
                movement: content.movement.movement.clone(),
                appearance: content.appearance.appearance.clone(),
                colour_groups: colours::groups(),
                hud: hud.pictures,
                map: hud.map_in(room.map.1)?.clone(),
                language,
                opening_hud: if matches!(origin, Start::Preparing(..)) {
                    game::content::OpeningHud::Load
                } else {
                    game::content::OpeningHud::Omit
                },
                room_of: import::world::id,
            },
        )
        .map_err(|fault| {
            data_failure(
                None,
                &format!("room content {}", crate::replay::failure_text(&fault)),
            )
        })?;
        let rules = reference_rules();
        if let Some(through) = room.seeded_inside_contents {
            state
                .load_whole_at_seed(
                    (&mut room_video, clock, &progress),
                    through,
                    &played,
                    &rules,
                )
                .map_err(seed_contents_failure)?;
        }
        let played = game::production::RoomAdmission::new((&state, &room_video), played, rules)
            .map_err(|fault| data_failure(None, &crate::replay::failure_text(&fault)))?;
        Ok(Self {
            state,
            clock,
            room_video: Box::new(room_video),
            cartridge: None,
            progress,
            played,
            room,
            content,
            hud,
            drawing,
            warning_picture,
            picture_scope: PictureScope::Room,
            #[cfg(test)]
            paired_gameplay: None,
            health_tail: None,
            early_map: None,
            witnesses,
            return_timing: return_timing::ReturnTiming::default(),
            cartridge_witness: None,
            language,
        })
    }

    fn seeded(
        seed: &FrameRecord,
        content: &ordinary::Content,
        rooms: &game::production::room_loading::Rooms,
    ) -> Result<
        (
            seed::Room,
            played::State,
            played::room_video::RoomVideo,
            played::frame::State,
            Progress,
        ),
        Outcome,
    > {
        let (mut room, mut seeded, progress) = seed::room(seed, content, &rooms.world)?;
        let (map_room, _) = room.map;
        let pending = seed::return_fetch(seed, &rooms.world)?;
        let (ceres_doors, owns_roster) =
            ceres_doors::seed_with_roster(&seed.wram, &seeded.enemies, pending.as_ref())?;
        if owns_roster {
            seeded.enemies = Vec::new();
            room.inputs.geometry.set_enemies(Vec::new());
        }
        let mut room_video = played::room_video::RoomVideo::default();
        let station = station::seed(&seed.wram, ceres_doors, room.ceres)?;
        if station.ridley.is_some() {
            ridley_ribs::admit(&mut room_video.video, seed)?;
        }
        seed::room_picture(seed, &mut room_video, &seeded, station.stage)?;
        let state = played::State {
            blackout: None,
            shaft_sound: shaft_sound::seed(&seed.wram)?,
            play_time: play_time::read(&seed.wram)?,
            clock_picture: played::clock_picture::ClockPicture::default(),
            room_tiles: played::room_tiles::ShaftBackground::Pending,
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
        Ok((room, state, room_video, frame::seed(&seed.wram)?, progress))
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
                vents_live: self.state.station.vents.len(),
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
        &mut self,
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
        let (more, stop) = explosion::through_shaft(shaft, rows, (previous, cuts))?;
        Ok((held.saturating_add(more), stop))
    }

    fn compare_cartridge(&self, record: &FrameRecord, cut: u64) -> Result<(), Outcome> {
        let Some(cartridge) = &self.cartridge else {
            return Ok(());
        };
        let witness = self
            .cartridge_witness
            .as_ref()
            .ok_or_else(|| data_failure(Some(cut), "played cartridge witness"))?;
        witness.compare((cartridge, &self.played.cartridge_format), (record, cut))?;
        power_on::compare_oam_dma(self.room_video.video.dma()[0], record, cut)
    }

    fn compare_departure_room(&self, record: &FrameRecord, cut: u64) -> Result<(), Outcome> {
        let Some(started) = self
            .cartridge
            .as_deref()
            .and_then(game::production::played::front_end::Cartridge::started)
        else {
            return Ok(());
        };
        if self.state.blackout.is_none() {
            return Ok(());
        }
        explosion::carry::check_placement_and_maps(
            (&self.state, &self.progress),
            started,
            record,
            cut,
        )
    }

    fn carry_blackout(
        &mut self,
        controller: Controller,
        next: u64,
    ) -> Result<(game::State, game::production::escape_departure::Content), Outcome> {
        use game::production::escape_departure::Shaft;
        (
            self.state,
            self.room_video,
            self.cartridge,
            self.clock,
            self.progress,
        ) = self.decode_room(next.saturating_sub(1))?;
        let unsupported = |dependency| Outcome::Unsupported {
            cut: Some(next),
            dependency,
        };
        let cartridge = self.cartridge.as_ref().ok_or_else(|| {
            unsupported("live shaft departure needs the selected cartridge".into())
        })?;
        let (room, entry_door, area, maps) = cartridge
            .started()
            .and_then(|selected| self.state.departure_room(selected, &self.progress))
            .filter(|(_, _, area, _)| *area == played::landing_site::Area::Ceres)
            .ok_or_else(|| {
                unsupported("live shaft departure needs Ceres placement and maps".into())
            })?;
        let shadows = self
            .state
            .departure_shadows(&self.room_video)
            .ok_or_else(|| {
                unsupported("live shaft departure needs the retained BG1 and BG2 shadows".into())
            })?;
        let landing = played::landing_site::State::new(area, maps, shadows);
        let (locked_hud, hud_content) = self.state.locked_hud(
            &self.played,
            self.played.rules(),
            &hud::frame(&self.room.hud, controller, None),
        );
        let scene = self.state.blackout.take().ok_or_else(|| {
            data_failure(Some(next), "live shaft departure lost the pending blackout")
        })?;
        let assets = explosion::live_content(
            (&self.content.movement.rom, &self.content.movement.assets),
            &self.played,
            self.played.cartridge_format.clone(),
            (hud_content, scene.ordinary().clone()),
        )?;
        let cartridge = self.cartridge.take().ok_or_else(|| {
            data_failure(
                Some(next),
                "live shaft departure lost the selected cartridge",
            )
        })?;
        let (blackout, video) = scene
            .into_blackout(
                (
                    &mut self.state,
                    &mut self.room_video,
                    self.clock,
                    &self.progress,
                ),
                *cartridge,
                locked_hud,
            )
            .map_err(|fault| {
                unsupported(format!(
                    "live shaft departure {}",
                    crate::replay::failure_text(&fault)
                ))
            })?;
        let shaft = Shaft {
            blackout,
            room,
            entry_door,
            landing,
        };
        Ok((
            explosion::shaft::world(shaft, video, std::mem::take(&mut self.progress)),
            assets,
        ))
    }

    fn passage_timing(&mut self, current: &FrameRecord) -> return_timing::CutTiming {
        self.return_timing.cut(
            self.state.passage.held(),
            &self.state.passage.doors,
            current,
        )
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
        let platform = self.passage_timing(current);
        let doors = &self.state.passage.doors;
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
                    && !shaft_native::fetch_retires(&self.state.station, doors))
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
                    && self.state.station.escape_shaft.is_none()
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
        cut: u64,
        frame: played::Frame<'_>,
        outputs: &played::Outputs,
    ) -> Result<(), Outcome> {
        if let Some(pair) = &mut self.paired_gameplay {
            pair.advance(
                cut,
                (frame, &self.played),
                (
                    &self.state,
                    &self.room_video,
                    self.clock,
                    &self.progress,
                    outputs,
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
        let preparing = self.state.arrival.preparing();
        if !preparing && polled(previous) {
            controller.check_poll(&previous.wram, cut)?;
        }
        let doors = self.state.passage.doors.clone();
        let final_room_work = matches!(
            &self.state.blackout,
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
            && (!self.state.station.vents.is_empty() || self.state.station.escape_shaft.is_some())
            && !finished(previous)
        {
            VentDraws::Room
        } else {
            VentDraws::Unowned
        };
        let passing = self.room_work(turn, vent_draws)?;
        let start = if warning::selected(&self.state.station) {
            None
        } else {
            super::hud::countdown_start(&previous.wram, &current.wram)?
        };
        let hud_frame = hud::frame(&self.room.hud, controller, start);
        let before = (
            scenes::blackout::FinishedPasses(self.clock.finished_frames),
            scenes::blackout::StatusBarFrames(self.clock.count.0),
            self.state.passage.room.entry.view.transform(),
        );
        let previous_shown = self.state.hud.shown.energy;
        let admitted = played::Frame {
            inputs: &inputs,
            passing: &passing,
            hud: &hud_frame,
        };
        let outputs = self
            .played
            .advance(
                (
                    &mut self.state,
                    &mut self.room_video,
                    self.cartridge.as_deref_mut(),
                    &mut self.clock,
                    &mut self.progress,
                ),
                admitted,
            )
            .map_err(|fault| Outcome::Unsupported {
                cut: Some(cut),
                dependency: format!("played frame {}", crate::replay::failure_text(&fault)),
            })?;
        #[cfg(test)]
        self.compare_paired(cut, admitted, &outputs)?;
        if self.cartridge.is_some() && arrival::handoff(previous, current)? != outputs.next_mode {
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
        let room_progress = self.blackout_turn(&outputs, &frame, before)?;
        let (mut expected, mut actual) = if self.state.arrival.preparing() {
            self.preparing_fields(current, place)?
        } else {
            self.compared(&frame, &outputs)?
        };
        if preparing && !self.state.arrival.preparing() {
            let fresh = super::progress::decode(&current.wram)?;
            let same = |value| Observation::quantity("progress.fresh-file", i64::from(value));
            expected.push(same(true));
            actual.push(same(fresh == self.progress));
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
        let mut inputs = self.room.inputs.clone();
        inputs.held = movement::pad(controller.held);
        inputs.pressed = movement::pad(controller.pressed);
        inputs.parity = parity(self.clock.finished_frames);
        inputs.camera_frame = ordinary::camera_frame(&previous.wram, &current.wram)?;
        if matches!(doors, Doors::Passing(_)) {
            inputs.camera_frame.lead_set = None;
        }
        inputs.activities[player::appearance::Activity::SpecialColourTime] =
            super::appearance::activities(&previous.wram)?
                [player::appearance::Activity::SpecialColourTime];
        (inputs.suit, inputs.grapple) = super::appearance::suit_and_grapple(&previous.wram)?;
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
                observed.played(&self.state, health, previous_shown)?;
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
        if self
            .witnesses
            .ordinary
            .iter()
            .any(|window| window.contains(frame.place))
        {
            let expected = ordinary::expected(&frame.current.wram, &self.content.appearance)?;
            let actual = ordinary::played_observations(
                &self.state,
                &self.content.appearance,
                outputs.movement.as_ref(),
            );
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
            let actual = map.played_actual(&self.state, position, cut)?;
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
            actual.extend(hud::video_observations(&self.room_video.video.memory.vram)?);
        }
        if let PictureScope::Fight(cursor) = self.picture_scope {
            let (native, model) = fight_picture::observations(
                frame.current,
                cursor,
                &self.room_video.video,
                outputs.station.attached_ridley_door.as_ref(),
            )?;
            expected.extend(native);
            actual.extend(model);
        }
        room_video::compare(
            &self.room_video,
            &self.state.station,
            frame,
            (expected, actual),
        )?;
        if let Some(scene) = &self.state.blackout {
            super::blackout::observe::live_scene(
                current,
                scene.scene(),
                &self.room_video.video,
                (expected, actual),
            )?;
        }
        shaft_dust::observations(self, frame, (expected, actual))?;
        ridley_ribs::compare(
            *frame,
            (&self.state, &self.room_video.video),
            &outputs.serviced_vram,
            (expected, actual),
        )?;
        expected.push(play_time::observation(play_time::read(&current.wram)?));
        actual.push(play_time::observation(self.state.play_time));
        compare(expected, actual).map_err(|fault| comparison_failure(cut, fault))?;
        samus_picture::compare(
            frame,
            &self.room_video.video,
            outputs.samus_body.clone(),
            expected,
        )?;
        Ok(())
    }

    fn blackout_turn(
        &mut self,
        outputs: &played::Outputs,
        frame: &Frame<'_>,
        (finished_passes, status_bar_frames, view): (
            scenes::blackout::FinishedPasses,
            scenes::blackout::StatusBarFrames,
            game::state::video::Mode7,
        ),
    ) -> Result<Option<ReadyForBlank>, Outcome> {
        use game::production::blackout::{LiveRoom, Publication, ReachCut};
        let Frame {
            previous,
            cut,
            passing,
            ..
        } = *frame;
        let publication = if passing.timing.publishes() {
            Publication::Requested
        } else {
            Publication::Held
        };
        let unsupported = |fault| Outcome::Unsupported {
            cut: None,
            dependency: format!(
                "live shaft blackout {}",
                crate::replay::failure_text(&fault)
            ),
        };
        match (
            &self.state.blackout,
            outputs.blackout_handoff.as_ref(),
            outputs.next_mode,
        ) {
            (None, Some(handoff), Some(Mode::Blackout)) => {
                let ordinary = self
                    .state
                    .ordinary_hud(super::blackout::seed::unproduced(previous)?)
                    .ok_or_else(|| data_failure(Some(cut), "live shaft blackout HUD inputs"))?;
                let held = (ordinary, self.language);
                self.state.blackout = Some(
                    LiveRoom::reached(
                        (&mut self.state, &mut self.room_video, self.clock),
                        handoff,
                        ReachCut {
                            finished_before_work: finished_passes,
                            status_bar_before_work: status_bar_frames,
                            publication,
                        },
                        held,
                    )
                    .map_err(unsupported)?,
                );
            }
            (_, Some(_), _) => {
                return Err(Outcome::Difference {
                    cut,
                    field: "shaft.elevator-reach".into(),
                });
            }
            (Some(_), None, _) if passing.timing.work_begun.began() => {
                let standing = game::production::blackout::StandingFrame::from_locked(
                    &self.state.samus,
                    self.state.camera.position(),
                    view,
                );
                return self
                    .state
                    .advance_blackout(
                        (&mut self.room_video, self.clock, &self.progress),
                        standing,
                        publication,
                    )
                    .map_err(unsupported);
            }
            (Some(live), None, _) if publication.requested() && live.pending_publication() => {
                self.state
                    .publish_blackout((&mut self.room_video, self.clock))
                    .map_err(unsupported)?;
            }
            (Some(_) | None, None, _) => {}
        }
        Ok(None)
    }

    fn preparing_fields(
        &self,
        current: &FrameRecord,
        place: (&str, u64),
    ) -> Result<(Vec<Observation>, Vec<Observation>), Outcome> {
        let mut expected = arrival::expected(&current.wram, arrival::CountObservation::Omitted)?;
        expected.push(frame::random_observation(frame::random(&current.wram)?));
        let mut actual = arrival::actual(self.state.arrival);
        actual.push(frame::random_observation(self.clock.random));
        expected.extend(frame::expected(&current.wram)?);
        actual.extend(frame::actual(self.clock));
        if self.witnesses.front_end()?.hud_visible(place) {
            expected.extend(hud::parts(super::hud::expected(&current.wram, &self.hud)?));
            expected.extend(hud::countdown(super::hud::countdown_origin(&current.wram)?));
            actual.extend(hud::parts(super::hud::initial(&self.state.hud, &self.hud)?));
            actual.extend(hud::countdown(self.state.hud.countdown));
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
                arrival::counted(self.state.arrival),
            )?);
        }
        Ok(fields)
    }

    fn actual(&self, frame: &Frame<'_>) -> Result<Vec<Observation>, Outcome> {
        let state = &self.state;
        let current = frame.current;
        let load = platform::room_load_left(current)?;
        let mut fields = samus::actual(&state.samus, &self.content.appearance);
        fields.extend(camera::initial(&state.camera));
        fields.push(passage::observation(
            matches!(state.passage.doors, Doors::Passing(_)).into(),
        ));
        fields.push(frame::random_observation(self.clock.random));
        if finished(current) {
            fields.extend(colours::observations(
                &state.palette,
                load,
                colours::Cut::Finished,
            ));
        }
        if finished(current) && load.is_none() {
            self.actual_station(&mut fields);
        }
        fields.extend(shaft::actual(&state.station));
        fields.extend(health::parts(&state.health));
        if frame.hud_settled() {
            fields.extend(hud::settled(
                super::hud::initial(&state.hud, &self.hud)?,
                load,
            ));
            fields.extend(hud::countdown(state.hud.countdown));
        }
        fields.extend(frame::actual(self.clock));
        fields.extend(arrival::actual(state.arrival));
        Ok(fields)
    }

    fn expected_station(&self, wram: &[u8], fields: &mut Vec<Observation>) -> Result<(), Outcome> {
        fields.extend(ceres_doors::expected(wram)?);
        if !self.retiring_return() {
            fields.extend(ridley::expected(wram)?);
        }
        fields.push(steam::state(steam::decode_shaft(wram)?.iter()));
        Ok(())
    }

    fn actual_station(&self, fields: &mut Vec<Observation>) {
        let station = &self.state.station;
        fields.extend(ceres_doors::actual(station));
        if !self.retiring_return() {
            fields.extend(ridley::actual(station));
        }
        fields.push(steam::station(station));
    }

    fn retiring_return(&self) -> bool {
        self.state.passage.held() == Some(data::assets::world::doorways::RIDLEY_TO_ESCAPE_58)
            && matches!(
                self.state.passage.doors,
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
                shaft_native::actual(&self.state, Some(outputs))
                    .into_iter()
                    .filter(outside),
            );
        }
        if let Some(hud) = &outputs.hud {
            expected.push(hud::expiry_expected(&current.wram)?);
            actual.push(hud::expiry_actual(hud.countdown.expiry));
        }
        if outputs.hud.is_some()
            && (!self.state.station.vents.is_empty() || self.state.station.escape_shaft.is_some())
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
            actual.extend(quake::actual(&self.state, outputs.quake));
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
        &mut self,
        frame: &Frame<'_>,
        outputs: &played::Outputs,
        (expected, actual): (&mut Vec<Observation>, &mut Vec<Observation>),
    ) -> Result<(), Outcome> {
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
            expected.push(ridley::expected_swish(previous, current)?);
        }
        if !self.retiring_return() {
            expected.extend(ridley::retreat::expected(current)?);
            expected.extend(ridley::flyby::expected(previous, current)?);
        }
        if self.state.station.warning.is_some() {
            actual.push(contact::actual("ridley.tail.hit", None));
            actual.push(ridley::swish(None));
        }
        let Some(run) = &outputs.station.ridley else {
            return Ok(());
        };
        actual.extend(ridley::retreat::actual(&self.state, Some(run)));
        if let Some(effects) = run.getaway {
            actual.extend(self.drawing.actual(&self.state, effects)?);
        }
        actual.push(contact::actual("ridley.tail.hit", run.hit));
        actual.push(ridley::swish(run.swish));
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
        let current = frame.current;
        if matches!(
            frame.place,
            ("chain-any-0001-DF45", 0 | 325) | ("chain-any-0005-E06B", 179)
        ) {
            expected.push(super::shaft_entry::expected_haze(current)?);
            actual.push(super::shaft_entry::haze_field(
                self.state.passage.room.entry.haze,
            ));
        }
        let load = platform::room_load_left(current)?;
        let retiring_return = self.retiring_return() && load.is_none();
        if retiring_return && !finished(current) {
            expected.extend(ceres_doors::expected(&current.wram)?);
            actual.extend(ceres_doors::actual(&self.state.station));
        }
        if retiring_return {
            expected.push(ridley::placement(&current.wram)?);
            actual.push(ridley::placed(self.state.station.ridley.as_ref()));
        }
        let shaft = frame.witnesses.shaft()?;
        if !shaft.entry.contains(frame.place) {
            return Ok(());
        }
        expected.extend(super::shaft_entry::expected(current)?);
        let room = &self.state.passage.room;
        actual.extend(super::shaft_entry::fields(
            &room.entry,
            &room.blocks.cells,
            &self.played.loader.slope_shapes,
        )?);
        platform::compare_shaft_background(
            &shaft.background,
            (self.state.room_tiles, &self.room_video.video),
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
        let current = frame.current;
        if finished(current) {
            return Ok(());
        }
        let observed = colours::observations(
            &colours::palette(&current.wram)?,
            load,
            colours::Cut::Partial,
        );
        let played = colours::observations(&self.state.palette, load, colours::Cut::Partial);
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
            actual.extend(ceres_doors::actual(&self.state.station));
            expected.push(steam::state(steam::decode_shaft(&current.wram)?.iter()));
            actual.push(steam::station(&self.state.station));
        }
        Ok(())
    }

    fn warning_fields(
        &mut self,
        frame: &Frame<'_>,
        outputs: &played::Outputs,
        (expected, actual): (&mut Vec<Observation>, &mut Vec<Observation>),
    ) -> Result<(), Outcome> {
        let warning_turn = matches!(
            frame.doors_before,
            Doors::Play
                | Doors::Passing(rooms::doors::Passage {
                    phase: rooms::doors::Phase::Quieting { .. },
                    ..
                })
        );
        if self.state.station.warning.is_some() && finished(frame.current) && warning_turn {
            let (warning_expected, warning_actual) = self.warning_picture.checked(
                frame,
                (&self.state, &self.room_video.video, &self.progress),
                outputs,
            )?;
            expected.extend(warning_expected);
            actual.extend(warning_actual);
        }
        if self.state.station.warning.is_some() {
            let (clock_expected, clock_actual) = self.warning_picture.clock(frame, &self.state)?;
            expected.extend(clock_expected);
            actual.extend(clock_actual);
        }
        Ok(())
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
    let hud = hud::frame(&run.room.hud, seed_controller(&seed).unwrap(), None);
    (
        run.state,
        run.clock,
        (*run.played).clone(),
        run.played.rules().clone(),
        run.room.inputs,
        hud,
    )
}
