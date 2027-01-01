use session::progress::Progress;
mod arrival;
mod background;
mod ceres_doors;
pub(super) mod cinematic;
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
pub(super) mod shaft_sound;
mod start;
mod station;
mod steam;
mod warning;
pub(crate) mod witnesses;
mod zebes;

use super::compare::{CompareFault, Observation, ObservationLanes, compare};
#[cfg(test)]
use super::movement;
use super::result::{Outcome, at};
use super::{Sources, camera, data_failure, health_tail, ordinary, read_lock};
use crate::source;
use game::VideoState;
use game::production::blackout::Blank;
use game::production::{Production, played};
use oracle_record::FrameRecord;
use platform::{
    Controller, is_fetch_active, is_finished, is_polled, music_reply, parity, passage_sounds,
};
use rooms::doors::{Doors, PassagePublication};
use rows::{ReportSeed, RowLocation};
use std::ops::ControlFlow;
use std::path::Path;

const ROOM_SEED: &[&str] = &[
    "equipped items",
    "running time at room entry",
    "no periodic energy loss",
    "Ridley's hits taken, held at 0: her shots against him have no owner here (the game's 11 is under the 50 and 100 his rules read)",
    "ammunition, reserve tanks and energy capacity",
    "item select and cancel bindings",
    "her map collected",
    "liquid (none)",
    "movement constraints at room entry",
    "Samus's shot charge at room entry",
    "cinematic and elevator status",
    "initial room geometry and actor hitboxes outside the Ceres doors",
    "initial camera screens, room size and tracking limits",
    "displayed, current and target colours at room entry",
    "the displayed brightness and blanking at the room seed",
    "progress at room entry, carried by production and updated when the warning reports defeat",
    "initial station stage where placement does not determine it",
    "the full cartridge battery for an ordinary room seed, with no save request",
    "frames and random sequence at room entry",
    "the camera position, occupants and last controller poll at room entry",
];

const ARRIVAL_SEED: &[&str] = &[
    "displayed, current and target colours at room entry",
    "finished frames, random sequence and last controller poll at arrival",
    "arrival light, health, quake, play time, language, control bindings, charge and enemy graphics in progress",
];

const POLLS: &str = "timing of controller polls";
const FINISHED: &str = "frame completion and publication timing";
const BEGAN: &str = "whether the previous turn completed before work began";
const ROOM_APPEARANCE: &str = "Ceres room turns: suit, grapple activity and special colour time";
const ROOM_CAMERA: &str = "Ceres room turns: stopped time and camera lead changes";

const PASSAGE_TIMING: &str =
    "passage timing: work starts, graphics, room population and early fade completions";

const ROOM_TIMING: &[&str] = &[POLLS, FINISHED, BEGAN];
const ROOM_AUDIO: &[&str] = &[
    "passage music queue and current song at the start of work",
    "passage sound queue readiness at the start of work",
];
const PREPARATION: &str = "timing of the first room's graphics and actor setup";
const FINAL_MUSIC: &str = "start of the first room's final music service";
const ROOM_READY: &str = "the first room's opening work completes";
const AMBIENT: &str = "ambient sound acknowledgements on the escape route";
const ROOM_MASKED: &[&str] = &[
    ROOM_SCANLINES,
    "room art, sprite details and layer composition outside the sampled picture (E1, E2, E3, E4)",
];
const START_MASKED: &[&str] = &[
    "the first visible results of room preparation outside the sampled colours and actors (R2, C1)",
];
const ROOM_SCANLINES: &str = "Ceres haze bands, the shaft's HUD and room scanline split, and Ridley's room scanline layer selection (E3, E4)";

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "status", content = "outcome", rename_all = "kebab-case")]
pub enum Stop {
    End,
    At(Outcome),
}

#[derive(Debug, PartialEq, Eq)]
struct ReplayStop {
    held: u64,
    stop: Stop,
}

impl ReplayStop {
    const fn refused(held: u64, outcome: Outcome) -> Self {
        Self {
            held,
            stop: Stop::At(outcome),
        }
    }

    fn refuse_on(held: u64, checked: Result<(), Outcome>) -> ControlFlow<Result<Self, Outcome>> {
        match checked {
            Ok(()) => ControlFlow::Continue(()),
            Err(outcome) => ControlFlow::Break(Ok(Self::refused(held, outcome))),
        }
    }

    const fn expected_end(held: u64) -> Self {
        Self {
            held,
            stop: Stop::End,
        }
    }
}

fn halted<T>(result: Result<T, Outcome>) -> ControlFlow<Result<ReplayStop, Outcome>, T> {
    match result {
        Ok(value) => ControlFlow::Continue(value),
        Err(outcome) => ControlFlow::Break(Err(outcome)),
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Report {
    pub row: String,
    pub start: u64,
    pub held: u64,
    pub stop: Stop,
    pub seed_held: &'static [&'static str],
    pub borrowed: Vec<&'static str>,
    pub masked: Vec<&'static str>,
}

fn word(wram: &[u8], at: source::WramWord) -> Result<u16, Outcome> {
    at.read(wram).map_err(|_| data_failure(None, at.name))
}

fn seed_contents_failure(fault: played::Fault) -> Outcome {
    if fault == played::Fault::SeedDraws {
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

fn warning_vram(seed: &FrameRecord) -> Result<game::state::video::Vram, Outcome> {
    seed.vram
        .clone()
        .try_into()
        .map_err(|_| data_failure(None, "warning admitted drawing"))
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
    let mut rows = rows::Rows::scheduled(&lock, lock_root(sources)?, &sources.cache, schedule)?;
    power_on::play(
        &mut rows,
        &sources.rom,
        lag_schedule::ROW,
        0..=lag_schedule::LAST,
    )
}

#[derive(Clone)]
struct ReplaySpan {
    row: String,
    start: u64,
    end: u64,
}

impl ReplaySpan {
    const fn following(&self) -> std::ops::RangeInclusive<u64> {
        self.start.saturating_add(1)..=self.end
    }

    fn report_seed(&self, seed_held: &'static [&'static str]) -> ReportSeed {
        ReportSeed {
            row: self.row.clone(),
            start: self.start,
            seed_held,
        }
    }

    const fn seeded_from_start(&self, seed: FrameRecord) -> rows::SeededCuts {
        rows::SeededCuts {
            seed,
            cuts: self.start..=self.end,
        }
    }

    const fn seeded(&self, seed: FrameRecord) -> rows::SeededCuts {
        rows::SeededCuts {
            seed,
            cuts: self.following(),
        }
    }
}

pub fn play(sources: &Sources, row: &str, start: u64, end: u64) -> Result<Report, Outcome> {
    let lock = read_lock(sources)?;
    let mut rows = open_rows(sources, &lock, row)?;
    let id = crate::lock::RowId(row.to_owned());
    match lock.row(&id).map(|listed| &listed.start) {
        Some(crate::lock::Start::PowerOn) => {
            power_on::play(&mut rows, &sources.rom, row, start..=end)
        }
        Some(crate::lock::Start::Seed { .. }) | None => play_seeded(
            sources,
            &mut rows,
            &ReplaySpan {
                row: row.to_owned(),
                start,
                end,
            },
        ),
    }
}

enum Route {
    Zebes,
    Explosion,
    Flight,
    Intro(intro::Part),
    Ordinary,
}

fn play_seeded(
    sources: &Sources,
    rows: &mut rows::Rows,
    span: &ReplaySpan,
) -> Result<Report, Outcome> {
    let seed = rows.record(span.start)?;
    match zebes_route(rows, &seed, span.start)? {
        Route::Zebes => zebes::play(rows, &sources.rom, &span.row, span.seeded_from_start(seed)),
        Route::Explosion => explosion::play(rows, &sources.rom, seed, span),
        Route::Flight => flight::play(rows, &sources.rom, &seed, span),
        Route::Intro(part) => intro::play(
            rows,
            &sources.rom,
            part,
            intro::Origin {
                span: span.clone(),
                seed,
            },
        ),
        Route::Ordinary => play_ordinary(sources, rows, span, seed),
    }
}

fn zebes_route(rows: &mut rows::Rows, seed: &FrameRecord, start: u64) -> Result<Route, Outcome> {
    match super::zebes::entry(seed).map_err(|outcome| at(start, outcome))? {
        super::zebes::Entry::BlankHandoff => Ok(Route::Zebes),
        super::zebes::Entry::Elsewhere => shaft_route(rows, seed, start),
    }
}

fn shaft_route(rows: &mut rows::Rows, seed: &FrameRecord, start: u64) -> Result<Route, Outcome> {
    match explosion::shaft::starts(seed)? {
        Some(_) => Ok(Route::Explosion),
        None => opening_route(rows, seed, start),
    }
}

fn opening_route(rows: &mut rows::Rows, seed: &FrameRecord, start: u64) -> Result<Route, Outcome> {
    match start.checked_sub(1) {
        Some(before) => pending_opening_route(rows, seed, before, start),
        None => flight_route(seed, start),
    }
}

fn pending_opening_route(
    rows: &mut rows::Rows,
    seed: &FrameRecord,
    before: u64,
    start: u64,
) -> Result<Route, Outcome> {
    match super::explosion::opening(seed)? {
        super::explosion::Opening::Pending => {
            match super::explosion::opening_pointer(&rows.record(before)?)? {
                super::explosion::Opening::Elsewhere => Ok(Route::Explosion),
                super::explosion::Opening::Pending => flight_route(seed, start),
            }
        }
        super::explosion::Opening::Elsewhere => flight_route(seed, start),
    }
}

fn flight_route(seed: &FrameRecord, start: u64) -> Result<Route, Outcome> {
    match flight::start(&seed.wram).map_err(|outcome| at(start, outcome))? {
        flight::Start::Begins => Ok(Route::Flight),
        flight::Start::Elsewhere => {
            match intro::starts(&seed.wram).map_err(|outcome| at(start, outcome))? {
                Some(part) => Ok(Route::Intro(part)),
                None => Ok(Route::Ordinary),
            }
        }
    }
}

fn play_ordinary(
    sources: &Sources,
    rows: &mut rows::Rows,
    span: &ReplaySpan,
    seed: FrameRecord,
) -> Result<Report, Outcome> {
    let content = ordinary::Content::load(&sources.rom)?;
    let witnesses = rows.witnesses()?;
    match Run::from_record(&seed, &content, &witnesses) {
        Ok(run) => {
            let expected = Witnessed::load(sources, span, &content, &witnesses)?;
            let expecting = Run {
                health_tail: expected.health_tail.as_deref(),
                early_map: expected.early_map.as_ref(),
                ..run
            };
            play_run(rows, span, seed, expecting)
        }
        Err(outcome) => {
            Ok(rows.report(span.report_seed(&[]), 0, Stop::At(at(span.start, outcome))))
        }
    }
}

struct Started {
    playback: rows::Playback,
    battery: Option<seed::Battery>,
}

fn play_run(
    rows: &mut rows::Rows,
    span: &ReplaySpan,
    seed: FrameRecord,
    mut run: Run,
) -> Result<Report, Outcome> {
    let preparing = run.view()?.state.arrival.is_preparing();
    let report_seed = span.report_seed(if preparing { ARRIVAL_SEED } else { ROOM_SEED });
    let battery_content = if preparing { None } else { Some(run.content) };
    match Started::load(seed, span.following(), battery_content) {
        Ok(started) => observe_battery(rows, &mut run, report_seed, started),
        Err(outcome) => Ok(rows.report(report_seed, 0, Stop::At(at(span.start, outcome)))),
    }
}

impl Started {
    fn load(
        seed: FrameRecord,
        cuts: std::ops::RangeInclusive<u64>,
        battery_content: Option<&ordinary::Content>,
    ) -> Result<Self, Outcome> {
        let controller = seed_controller(&seed)?;
        let battery = match battery_content {
            Some(content) => Some(seed::Battery::load(&seed, content.assets.save.clone())?),
            None => None,
        };
        Ok(Self {
            playback: rows::Playback::new(seed, controller, cuts),
            battery,
        })
    }
}

fn observe_battery(
    rows: &mut rows::Rows,
    run: &mut Run,
    report_seed: ReportSeed,
    Started { playback, battery }: Started,
) -> Result<Report, Outcome> {
    let ReplayStop { held, stop } = run.through_observing(rows, playback, battery)?;
    Ok(rows.report(report_seed, held, stop))
}

fn check_play_cut(before: &played::State, turn: &rows::Turn) -> Result<(), Outcome> {
    let previous = &turn.previous;
    let current = &turn.current;
    let controller = turn.controller;
    let cut = turn.cut;
    let preparing = before.arrival.is_preparing();
    if !preparing && is_polled(previous) {
        controller.check_poll(&previous.wram, cut)?;
    }
    if !preparing
        && before.passage.doors == Doors::Play
        && !is_finished(current)
        && (!matches!(
            &before.blackout,
            Some(scene) if scene.has_final_work()
        ) || !super::blackout::is_final_overrun(previous, current))
    {
        Err(Outcome::Unsupported {
            cut: None,
            dependency: "lag cut in play (T1)".into(),
        })
    } else {
        Ok(())
    }
}

fn seed_controller(seed: &FrameRecord) -> Result<Controller, Outcome> {
    let controller = Controller::seeded(&seed.wram)?;
    let oracle_record::Pad(pad) = seed.pad;
    if is_polled(seed) && pad != controller.held {
        Err(data_failure(None, "played pad alignment"))
    } else {
        Ok(controller)
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Frame<'a> {
    witnesses: &'a witnesses::Witnesses,
    previous: &'a FrameRecord,
    current: &'a FrameRecord,
    cut: u64,
    doors_before: &'a Doors,
    passing: &'a played::passage::Passing,
    place: RowLocation<&'a str>,
}

impl Frame<'_> {
    fn is_hud_settled(&self) -> bool {
        is_finished(self.current) || !is_fetch_active(self.doors_before)
    }
}

#[derive(Clone)]
pub(crate) struct Run<'a> {
    production: Production,
    outgoing: Option<Production>,
    played: game::production::RoomAdmission,
    room: Option<seed::Room>,
    content: &'a ordinary::Content,
    warning_picture: warning::Picture,
    picture_scope: PictureScope,
    #[cfg(test)]
    paired_gameplay: Option<shaft_native::indexed::paired::Witness>,
    health_tail: Option<&'a [health_tail::Expected]>,
    early_map: Option<&'a super::early_map::Expectations>,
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

struct SeededRoom {
    room: seed::Room,
    state: played::State,
    video: Box<played::room_video::RoomVideo>,
    clock: played::frame::State,
    progress: Progress,
}

struct RoomEntry {
    production: Production,
    played: game::production::RoomAdmission,
    room: Option<seed::Room>,
    warning_picture: warning::Picture,
    cartridge_witness: Option<power_on::CartridgeWitness>,
}

fn in_area(room: seed::Room, area: types::Area) -> Result<seed::Room, Outcome> {
    if room.area == area {
        Ok(room)
    } else {
        Err(data_failure(None, "station start map"))
    }
}

fn room_content(
    content: &ordinary::Content,
    intake: game::content::RoomIntake,
) -> Result<game::production::RoomAdmission, Outcome> {
    game::production::RoomAdmission::from_cartridge(&content.assets, intake)
        .map_err(|fault| room_failure(&fault))
}

fn room_failure(fault: &game::content::ImportFault) -> Outcome {
    data_failure(
        None,
        &format!("room content {}", crate::replay::failure_text(fault)),
    )
}

enum Start<'seed> {
    Live(Production, Box<power_on::CartridgeWitness>),
    Seeded {
        record: &'seed FrameRecord,
        picture: SeedPicture,
    },
    Preparing(start::Arrival<'seed>),
}

struct SeedStart<'seed> {
    record: &'seed FrameRecord,
    picture: SeedPicture,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SeedPicture {
    Room,
    Fight,
}

fn admit_room(
    origin: Start<'_>,
    content: &ordinary::Content,
    language: types::options::Language,
) -> Result<RoomEntry, Outcome> {
    match origin {
        Start::Live(production, witness) => admit_live(production, *witness, content),
        Start::Preparing(arrival) => admit_preparing(arrival, content, language),
        Start::Seeded { record, picture } => {
            admit_seeded(&SeedStart { record, picture }, content, language)
        }
    }
}

fn admit_live(
    production: Production,
    witness: power_on::CartridgeWitness,
    content: &ordinary::Content,
) -> Result<RoomEntry, Outcome> {
    let played = production
        .station()
        .ok_or_else(|| data_failure(None, "expected station admission"))?
        .clone();
    Ok(RoomEntry {
        production,
        played,
        room: None,
        warning_picture: warning::Picture::new(content, warning::WarningPlane::Unadmitted)?,
        cartridge_witness: Some(witness),
    })
}

fn admit_preparing(
    arrival: start::Arrival<'_>,
    content: &ordinary::Content,
    language: types::options::Language,
) -> Result<RoomEntry, Outcome> {
    let area = content
        .assets
        .rooms
        .starts
        .station_start()
        .and_then(|place| types::Area::try_from(place.key.area).ok())
        .ok_or_else(|| data_failure(None, "station start area"))?;
    let played = room_content(
        content,
        game::content::RoomIntake {
            sprites: render::budget::Rules::REFERENCE,
            area,
            language,
            opening_hud: game::content::OpeningHud::Load,
        },
    )?;
    let start::AdmittedArrival {
        production,
        room: admitted,
    } = arrival.admit(&played)?;
    let room = in_area(admitted, area)?;
    let picture = warning::Picture::new(content, warning::WarningPlane::Unadmitted)?;
    Ok(RoomEntry {
        production,
        played,
        room: Some(room),
        warning_picture: picture,
        cartridge_witness: None,
    })
}

fn admit_seeded(
    origin: &SeedStart<'_>,
    content: &ordinary::Content,
    language: types::options::Language,
) -> Result<RoomEntry, Outcome> {
    let seed = origin.record;
    let recorded = seed::room(seed, content, &content.assets.rooms.world)?;
    let played = room_content(
        content,
        game::content::RoomIntake {
            sprites: render::budget::Rules::REFERENCE,
            area: recorded.held.area,
            language,
            opening_hud: game::content::OpeningHud::Omit,
        },
    )?;
    let mut seeded = Run::seeded(seed, content, recorded, &played)?;
    let picture = warning::Picture::at_entry(origin, content, &mut seeded.video)?;
    seeded.load_contents(&played)?;
    if origin.picture == SeedPicture::Fight {
        fight_picture::admit(&mut seeded.video.video, seed)?;
    }
    seeded.into_entry(played, picture)
}

impl SeededRoom {
    fn load_contents(&mut self, played: &game::production::RoomAdmission) -> Result<(), Outcome> {
        if let Some(through) = self.room.seeded_inside_contents {
            self.state
                .load_seeded(
                    through,
                    played::passage::Seeded {
                        room_video: &mut self.video,
                        clock: self.clock,
                        progress: &self.progress,
                        content: played.content(),
                        rules: played.rules(),
                    },
                )
                .map_err(seed_contents_failure)?;
        }
        Ok(())
    }

    fn into_entry(
        self,
        played: game::production::RoomAdmission,
        warning_picture: warning::Picture,
    ) -> Result<RoomEntry, Outcome> {
        let production = played
            .admit(game::production::RoomSnapshot {
                room: self.state,
                video: self.video,
                cartridge: None,
                clock: self.clock,
                progress: self.progress,
            })
            .map_err(|fault| data_failure(None, &crate::replay::failure_text(&fault)))?;
        Ok(RoomEntry {
            production,
            played,
            room: Some(self.room),
            warning_picture,
            cartridge_witness: None,
        })
    }
}

struct ComparedTurn {
    turn: rows::Turn,
    fields: Vec<Observation>,
    handoff: Option<Blank>,
}

enum CutCheck<'m, Value> {
    None,
    Battery(Box<seed::Battery>),
    Compared(&'m mut dyn FnMut(Value, &Run<'_>, WitnessedCut) -> Result<Value, Outcome>),
}

impl<Value> CutCheck<'_, Value> {
    fn recorded(&mut self, record: &FrameRecord, cut: u64) -> Result<(), Outcome> {
        match self {
            Self::Battery(saved) => saved.held(record, cut),
            Self::Compared(_) | Self::None => Ok(()),
        }
    }
}

struct WitnessedCut {
    cut: u64,
    fields: Vec<Observation>,
}

struct Witness<Value> {
    playback: rows::Playback,
    value: Value,
}

#[derive(Debug, PartialEq, Eq)]
struct NoWitness;

#[derive(Debug, PartialEq, Eq)]
struct Collected<Value> {
    replay: ReplayStop,
    value: Value,
}

#[derive(PartialEq, Eq)]
struct TurnOutput {
    fields: Vec<Observation>,
    outputs: played::Outputs,
}

#[derive(PartialEq, Eq)]
struct RoomFrameResult {
    fields: Vec<Observation>,
    outputs: played::Outputs,
    blackout: Option<Blank>,
}

pub(crate) struct Room<'a> {
    pub(crate) state: &'a played::State,
    pub(crate) clock: played::frame::State,
    pub(crate) video: &'a played::room_video::RoomVideo,
    progress: &'a Progress,
}

fn advance_checked(
    production: &mut Production,
    input: game::production::SceneFrame<'_>,
    cut: u64,
    checkpoint: Option<u64>,
) -> Result<game::production::Bus, Outcome> {
    let decoded = checkpoint
        .map(|prior| restored_production(production, prior))
        .transpose()?;
    let output = production
        .advance(input.into())
        .map_err(|fault| played_failure(&fault, cut))?;
    match decoded {
        Some(mut restored) => {
            let replayed = restored.advance(input.into());
            if is_checkpoint_diverged(replayed.as_ref(), &output, &restored, production) {
                Err(Outcome::CheckpointFailure { cut })
            } else {
                Ok(output)
            }
        }
        None => Ok(output),
    }
}

fn is_checkpoint_diverged(
    replayed: Result<&game::production::Bus, &game::production::ProductionFault>,
    output: &game::production::Bus,
    restored: &Production,
    live: &Production,
) -> bool {
    replayed != Ok(output) || restored != live
}

fn played_failure(fault: &game::production::ProductionFault, cut: u64) -> Outcome {
    use game::production::{ProductionFault, Unsupported};
    let &ProductionFault::Unsupported(Unsupported::CeresFlight(reason)) = fault else {
        return Outcome::Unsupported {
            cut: Some(cut),
            dependency: format!("played frame {}", crate::replay::failure_text(fault)),
        };
    };
    flight::advance_failure(reason, cut)
}

fn admit_readiness(rows: &mut rows::Rows, start: played::arrival::Readiness) {
    use played::arrival::Readiness;
    match start {
        Readiness::FinalMusicWait => rows.admit(&[FINAL_MUSIC], &[]),
        Readiness::Ready => rows.admit(&[ROOM_READY], &[]),
        Readiness::NotYet
        | Readiness::StandardBackground
        | Readiness::StandardObjectsFinished
        | Readiness::BeamGraphics
        | Readiness::RoomEffects
        | Readiness::EnemyGraphics
        | Readiness::EnemyActors => {}
    }
}

fn restored_production(live: &Production, cut: u64) -> Result<Production, Outcome> {
    let saved = live
        .save()
        .map_err(|_| Outcome::CheckpointFailure { cut })?;
    let restored = live
        .restore_from(&saved)
        .map_err(|_| Outcome::CheckpointFailure { cut })?;
    if &restored == live {
        Ok(restored)
    } else {
        Err(Outcome::CheckpointFailure { cut })
    }
}

fn room(production: &Production) -> Result<Room<'_>, Outcome> {
    let (Some(state), Some(VideoState::Room(video)), Some(clock), Some(progress)) = (
        production.played(),
        production.video_state(),
        production.frame_clock(),
        production.progress(),
    ) else {
        return Err(data_failure(None, "expected an admitted room"));
    };
    Ok(Room {
        state,
        clock,
        video,
        progress,
    })
}

fn unwitnessed(
    run: &mut Run,
    rows: &mut rows::Rows,
    playback: rows::Playback,
    battery: Option<seed::Battery>,
) -> Result<ReplayStop, Outcome> {
    let check = match battery {
        Some(saved) => CutCheck::Battery(Box::new(saved)),
        None => CutCheck::None,
    };
    let unchecked = Witness {
        playback,
        value: NoWitness,
    };
    through_with(run, rows, check, unchecked).map(|played| played.replay)
}

fn through_with<Value>(
    run: &mut Run,
    rows: &mut rows::Rows,
    check: CutCheck<'_, Value>,
    Witness { playback, value }: Witness<Value>,
) -> Result<Collected<Value>, Outcome> {
    let rows::Playback {
        previous,
        controller,
        cuts,
    } = playback;
    let &end = cuts.end();
    let start = Witnessing {
        fold: WitnessFold {
            check,
            end,
            held: 0,
            value,
        },
        previous,
        controller,
    };
    match cuts
        .into_iter()
        .try_fold(start, |witnessing, cut| witnessing.cut(run, rows, cut))
    {
        ControlFlow::Continue(Witnessing { fold, .. }) => Ok(fold.ended()),
        ControlFlow::Break(stopped) => stopped,
    }
}

struct Witnessing<'m, Value> {
    fold: WitnessFold<'m, Value>,
    previous: FrameRecord,
    controller: Controller,
}

struct WitnessFold<'m, Value> {
    check: CutCheck<'m, Value>,
    end: u64,
    held: u64,
    value: Value,
}

impl<Value> Witnessing<'_, Value> {
    fn cut(
        self,
        run: &mut Run,
        rows: &mut rows::Rows,
        cut: u64,
    ) -> ControlFlow<Result<Collected<Value>, Outcome>, Self> {
        match self.turn(run, rows, cut) {
            Ok(witnessed) => witnessed.map_break(Ok),
            Err(fault) => ControlFlow::Break(Err(fault)),
        }
    }

    fn turn(
        self,
        run: &mut Run,
        rows: &mut rows::Rows,
        cut: u64,
    ) -> Result<ControlFlow<Collected<Value>, Self>, Outcome> {
        let Self {
            mut fold,
            previous,
            controller,
        } = self;
        let rows::JoinedCut { current, place } = rows.joined_cut(cut, &previous)?;
        let turn = rows::Turn {
            controller,
            previous,
            current,
            cut,
            place,
        };
        match run.compared_turn(rows, turn, &mut fold.check) {
            Ok(compared) => fold.compared(run, rows, compared),
            Err(outcome) => Ok(ControlFlow::Break(Collected {
                replay: ReplayStop::refused(fold.held, at(cut, outcome)),
                value: fold.value,
            })),
        }
    }
}

impl<'m, Value> WitnessFold<'m, Value> {
    fn compared(
        mut self,
        run: &mut Run,
        rows: &mut rows::Rows,
        ComparedTurn {
            turn,
            fields,
            handoff,
        }: ComparedTurn,
    ) -> Result<ControlFlow<Collected<Value>, Witnessing<'m, Value>>, Outcome> {
        let cut = turn.cut;
        let value = match &mut self.check {
            CutCheck::Compared(matched) => matched(self.value, run, WitnessedCut { cut, fields })?,
            CutCheck::Battery(_) | CutCheck::None => self.value,
        };
        rows.checked_checkpoint(cut.saturating_sub(1))?;
        #[cfg(test)]
        rows.sample(cut, &run.production, run.outgoing.as_ref());
        let held = self.held.saturating_add(1);
        if handoff.is_some() && cut < self.end {
            let window = cuts_after(turn.current, cut, self.end);
            let replay = run.finish_shaft(rows, window, held)?;
            Ok(ControlFlow::Break(Collected { replay, value }))
        } else {
            Ok(ControlFlow::Continue(Witnessing {
                fold: Self {
                    held,
                    value,
                    ..self
                },
                controller: turn.controller.read(&turn.current),
                previous: turn.current,
            }))
        }
    }

    fn ended(self) -> Collected<Value> {
        Collected {
            replay: ReplayStop::expected_end(self.held),
            value: self.value,
        }
    }
}

fn shaft_actor_fields(
    frame: &Frame<'_>,
    outputs: &played::Outputs,
    live: &Room<'_>,
    ObservationLanes { expected, actual }: &mut ObservationLanes<Vec<Observation>>,
) -> Result<(), Outcome> {
    if frame.witnesses.shaft()?.has_actors(frame.place) {
        let loading = platform::room_load_left(frame.current)?;
        let shown = |o: &Observation| loading.is_none() || o.field != shaft_native::PLACED;
        expected.extend(shaft_native::expected(frame)?.into_iter().filter(shown));
        actual.extend(
            shaft_native::actual(live.state, Some(outputs))?
                .into_iter()
                .filter(shown),
        );
    }
    Ok(())
}

fn hud_fields(
    &Frame {
        previous, current, ..
    }: &Frame<'_>,
    outputs: &played::Outputs,
    live: &Room<'_>,
    ObservationLanes { expected, actual }: &mut ObservationLanes<Vec<Observation>>,
) -> Result<(), Outcome> {
    if let Some(hud) = &outputs.hud {
        expected.push(hud::expiry_expected(&current.wram)?);
        actual.push(hud::expiry_actual(hud.countdown.expiry)?);
    }
    if outputs.hud.is_some()
        && (live.state.station.actors.vents().next().is_some()
            || live.state.station.escape_shaft.is_some())
    {
        expected.insert(0, steam::expected_hit(&previous.wram, &current.wram)?);
        actual.push(steam::actual_hit(outputs.station.steam_hit)?);
    }
    Ok(())
}

fn ridley_contact_fields(
    &Frame {
        previous, current, ..
    }: &Frame<'_>,
    outputs: &played::Outputs,
    ObservationLanes { expected, actual }: &mut ObservationLanes<Vec<Observation>>,
) -> Result<(), Outcome> {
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
        actual.extend(ridley::sounds(outputs.station.ridley.as_ref())?);
    }
    Ok(())
}

fn ridley_retreat_fields(
    &Frame {
        previous, current, ..
    }: &Frame<'_>,
    outputs: &played::Outputs,
    live: &Room<'_>,
    ObservationLanes { expected, actual }: &mut ObservationLanes<Vec<Observation>>,
) -> Result<(), Outcome> {
    expected.extend(ridley::retreat::expected(current)?);
    ridley::retreat::colours(
        current,
        &live.video.video,
        ObservationLanes { expected, actual },
    )?;
    let ObservationLanes {
        expected: native,
        actual: produced,
    } = ridley::flyby::observations(
        previous,
        current,
        live,
        outputs.station.ridley.as_ref().and_then(|run| run.getaway),
    )?;
    expected.extend(native);
    actual.extend(produced);
    Ok(())
}

fn haze_fields(
    frame: &Frame<'_>,
    live: &Room<'_>,
    ObservationLanes { expected, actual }: &mut ObservationLanes<Vec<Observation>>,
) -> Result<(), Outcome> {
    if matches!(
        frame.place,
        RowLocation {
            row: "chain-any-0001-DF45",
            local_cut: 0 | 325
        } | RowLocation {
            row: "chain-any-0005-E06B",
            local_cut: 179
        }
    ) {
        expected.push(super::shaft_entry::expected_haze(frame.current)?);
        actual.push(super::shaft_entry::haze_field(
            live.state.passage.room.entry.haze,
        )?);
    }
    Ok(())
}

fn clock_fields(
    outputs: &played::Outputs,
    frame: &Frame<'_>,
    live: &Room<'_>,
    ObservationLanes {
        expected: recorded,
        actual: produced,
    }: &mut ObservationLanes<Vec<Observation>>,
) -> Result<(), Outcome> {
    recorded.push(play_time::observation(play_time::read(
        &frame.current.wram,
    )?));
    produced.push(play_time::observation(live.state.play_time));
    compare(recorded, produced).map_err(|fault| comparison_failure(frame.cut, fault))?;
    samus_picture::compare(
        frame,
        &live.video.video,
        outputs.samus_body.clone(),
        recorded,
    )
}

struct SeededPassage {
    doors: Vec<ceres_doors::SlottedDoor>,
    room: played::passage::Room,
}

fn seeded_doors(
    seed: &FrameRecord,
    seeded: played::passage::Room,
    pending: Option<&seed::ReturnFetch>,
    admission: &game::production::RoomAdmission,
) -> Result<SeededPassage, Outcome> {
    let ceres_doors::SeededDoors { doors, roster } =
        ceres_doors::seed_with_roster(&seed.wram, &seeded.enemies, pending, admission)?;
    let room = if roster == ceres_doors::Roster::CeresDoors {
        played::passage::Room {
            enemies: Vec::new(),
            ..seeded
        }
    } else {
        seeded
    };
    Ok(SeededPassage { doors, room })
}

fn seeded_video(
    seed: &FrameRecord,
    room: &played::passage::Room,
    station: &played::station::State,
) -> Result<Box<played::room_video::RoomVideo>, Outcome> {
    let mut room_video = played::room_video::RoomVideo::default();
    if station.actors.ridley().is_some() {
        ridley_ribs::admit(&mut room_video.video, seed)?;
        let admitted = ridley::flyby::admit(std::mem::take(&mut room_video.video), seed)?;
        room_video.restore_video(admitted);
    }
    seed::room_picture(seed, &mut room_video, room, station.stage)?;
    let tables = seed_tables(&room_video.video)?;
    let _ = room_video.sprite_tables.insert(tables);
    Ok(Box::new(room_video))
}

fn seed_tables(
    video: &game::state::video::Video,
) -> Result<game::production::blackout::Tables, Outcome> {
    use game::exact::sprites::table::admit;
    let rules = video.batch.sprites.rules;
    let read =
        |oam| admit(rules, oam).map_err(|why| seed_contents_failure(played::Fault::Sprites(why)));
    Ok(game::production::blackout::Tables {
        prepared: read(&video.batch.oam)?,
        published: read(&video.memory.oam)?,
    })
}

struct SeededParts {
    doors: Doors,
    room: played::passage::Room,
    map_room: ::hud::Room,
    station: played::station::State,
}

fn seeded_state(
    seed: &FrameRecord,
    content: &ordinary::Content,
    SeededParts {
        doors,
        room,
        map_room,
        station,
    }: SeededParts,
) -> Result<played::State, Outcome> {
    Ok(played::State {
        blackout: None,
        sender: shaft_sound::seed(&seed.wram)?,
        play_time: play_time::read(&seed.wram)?,
        room_tiles: played::ShaftBackground::Pending,
        samus: samus::seed(&seed.wram, &content.appearance)?,
        camera: camera::seed(&seed.wram)?,
        exposure: seed::room_exposure(&seed.wram)?,
        passage: played::passage::State {
            doors,
            room,
            station: seed::station_selector(&seed.wram)?,
            map_room,
        },
        palette: colours::palette(&seed.wram)?,
        health: health_tail::decode(&seed.wram, None)?,
        hud: super::hud::decode_state(&seed.wram)?,
        station,
        quake: quake::seed(&seed.wram)?,
        arrival: arrival::seed(&seed.wram)?,
    })
}

const fn cuts_after(seed: FrameRecord, cut: u64, end: u64) -> rows::SeededCuts {
    rows::SeededCuts {
        seed,
        cuts: cut.saturating_add(1)..=end,
    }
}

struct Witnessed {
    health_tail: Option<Vec<health_tail::Expected>>,
    early_map: Option<super::early_map::Expectations>,
}

impl Witnessed {
    fn load(
        sources: &Sources,
        span: &ReplaySpan,
        content: &ordinary::Content,
        witnesses: &witnesses::Witnesses,
    ) -> Result<Self, Outcome> {
        let row = span.row.as_str();
        let start = span.start;
        let end = span.end;
        let health_tail = if witnesses.health_tail.has_tail_overlap(row, start, end) {
            Some(witnesses.health_tail.load(&sources.native)?)
        } else {
            None
        };
        let map = &witnesses.early_map;
        let early_map =
            if map.window.row == row && start < map.window.last && end >= map.window.first {
                let window = super::index::Window {
                    row: row.to_owned(),
                    origin: map.window.first.saturating_sub(1),
                    cuts: map.window.first..=map.window.last,
                };
                Some(super::early_map::Expectations::for_played(
                    &map.expected,
                    &window,
                    sources,
                    content,
                )?)
            } else {
                None
            };
        Ok(Self {
            health_tail,
            early_map,
        })
    }
}

impl Run<'_> {
    fn view(&self) -> Result<Room<'_>, Outcome> {
        match &self.outgoing {
            Some(outgoing) => room(outgoing),
            None => room(&self.production),
        }
    }

    #[cfg(test)]
    fn edit_room(&mut self, change: impl FnOnce(&mut game::production::RoomSnapshot)) {
        let mut snapshot = self.room_snapshot();
        change(&mut snapshot);
        self.admit_room(snapshot);
    }

    #[cfg(test)]
    fn room_snapshot(&self) -> game::production::RoomSnapshot {
        game::production::RoomAdmission::into_room(self.production.clone()).unwrap()
    }

    #[cfg(test)]
    fn admit_room(&mut self, snapshot: game::production::RoomSnapshot) {
        self.admit_snapshot(snapshot).unwrap();
    }

    #[cfg(test)]
    fn admit_snapshot(
        &mut self,
        snapshot: game::production::RoomSnapshot,
    ) -> Result<(), game::production::AdmissionFault> {
        self.production = self.played.admit(snapshot)?;
        Ok(())
    }

    fn reload_room(&mut self, cut: u64) -> Result<(), Outcome> {
        self.production = self.decode_room(cut)?;
        Ok(())
    }

    #[cfg(test)]
    fn replace_production(&mut self, production: Production) {
        self.production = production;
    }

    const fn scope_pictures(&mut self, scope: PictureScope) {
        self.picture_scope = scope;
    }

    #[cfg(test)]
    fn pair_gameplay(&mut self, witness: shaft_native::indexed::paired::Witness) {
        self.paired_gameplay = Some(witness);
    }

    fn decode_room(&self, cut: u64) -> Result<Production, Outcome> {
        restored_production(&self.production, cut)
    }

    fn restore_room(&self, cut: u64) -> Result<Self, Outcome> {
        Ok(Self {
            production: self.decode_room(cut)?,
            outgoing: None,
            played: self.played.clone(),
            room: self.room.clone(),
            content: self.content,
            warning_picture: self.warning_picture.clone(),
            picture_scope: self.picture_scope,
            #[cfg(test)]
            paired_gameplay: None,
            health_tail: self.health_tail,
            early_map: self.early_map,
            witnesses: self.witnesses,
            return_timing: self.return_timing,
            cartridge_witness: self.cartridge_witness.clone(),
            language: self.language,
        })
    }

    fn for_case<'a>(
        seed: &FrameRecord,
        content: &'a ordinary::Content,
        case: &'a super::index::Case<super::index::Borrowed>,
    ) -> Result<Run<'a>, Outcome> {
        let witnesses = witnesses::selected(case)?;
        if matches!(
            case.expectations.played,
            Some(super::index::PlayedWindow::FightPicture { .. })
        ) {
            Run::load(
                Start::Seeded {
                    record: seed,
                    picture: SeedPicture::Fight,
                },
                content,
                witnesses,
            )
        } else {
            Run::from_record(seed, content, witnesses)
        }
    }

    fn from_record<'a>(
        seed: &FrameRecord,
        content: &'a ordinary::Content,
        witnesses: &'a witnesses::Witnesses,
    ) -> Result<Run<'a>, Outcome> {
        let arrival = arrival::seed(&seed.wram)?;
        let origin = if arrival.is_preparing() {
            Start::Preparing(start::Arrival::Seed(seed, arrival.arrival.brightness))
        } else {
            Start::Seeded {
                record: seed,
                picture: SeedPicture::Room,
            }
        };
        Run::load(origin, content, witnesses)
    }

    fn load<'a>(
        origin: Start<'_>,
        content: &'a ordinary::Content,
        witnesses: &'a witnesses::Witnesses,
    ) -> Result<Run<'a>, Outcome> {
        let language = match &origin {
            Start::Live(production, _) => {
                production
                    .cartridge()
                    .and_then(played::front_end::Cartridge::started)
                    .ok_or_else(|| data_failure(None, "expected a started file at the station"))?
                    .profile
                    .settings
                    .language
            }
            Start::Preparing(arrival) => arrival.language()?,
            Start::Seeded { record, .. } => seed::language(&record.wram)?,
        };
        let entry = admit_room(origin, content, language)?;
        Ok(Run {
            production: entry.production,
            outgoing: None,
            played: entry.played,
            room: entry.room,
            content,
            warning_picture: entry.warning_picture,
            picture_scope: PictureScope::Room,
            #[cfg(test)]
            paired_gameplay: None,
            health_tail: None,
            early_map: None,
            witnesses,
            return_timing: return_timing::ReturnTiming::Available,
            cartridge_witness: entry.cartridge_witness,
            language,
        })
    }

    fn seeded(
        seed: &FrameRecord,
        content: &ordinary::Content,
        seed::RecordedRoom {
            held: room,
            passage,
            progress,
        }: seed::RecordedRoom,
        admission: &game::production::RoomAdmission,
    ) -> Result<SeededRoom, Outcome> {
        let pending = seed::return_fetch(seed, &content.assets.rooms.world)?;
        let seeded = seeded_doors(seed, passage, pending.as_ref(), admission)?;
        let station = station::seed(&seed.wram, seeded.doors, room.ceres, admission.content())?;
        let video = seeded_video(seed, &seeded.room, &station)?;
        let doors = match pending {
            Some(inside) => Doors::Passing(inside.passage),
            None => Doors::Play,
        };
        let state = seeded_state(
            seed,
            content,
            SeededParts {
                doors,
                room: seeded.room,
                map_room: room.map_location,
                station,
            },
        )?;
        Ok(SeededRoom {
            room,
            state,
            video,
            clock: frame::seed(&seed.wram)?,
            progress,
        })
    }

    fn through(
        &mut self,
        rows: &mut rows::Rows,
        playback: rows::Playback,
    ) -> Result<ReplayStop, Outcome> {
        unwitnessed(self, rows, playback, None)
    }

    fn through_observing(
        &mut self,
        rows: &mut rows::Rows,
        playback: rows::Playback,
        battery: Option<seed::Battery>,
    ) -> Result<ReplayStop, Outcome> {
        unwitnessed(self, rows, playback, battery)
    }

    fn witness_through<Value>(
        &mut self,
        rows: &mut rows::Rows,
        witness: Witness<Value>,
        mut matched: impl FnMut(Value, &Run<'_>, WitnessedCut) -> Result<Value, Outcome>,
    ) -> Result<Collected<Value>, Outcome> {
        through_with(self, rows, CutCheck::Compared(&mut matched), witness)
    }

    fn compared_turn<Value>(
        &mut self,
        rows: &mut rows::Rows,
        turn: rows::Turn,
        check: &mut CutCheck<'_, Value>,
    ) -> Result<ComparedTurn, Outcome> {
        let checkpoint = if rows.is_proving_checkpoints() || matches!(check, CutCheck::Compared(_))
        {
            Some(self.restore_room(turn.cut.saturating_sub(1))?)
        } else {
            None
        };
        let direct = self.advance_room_frame(&turn, Some(rows))?;
        let current = &turn.current;
        let cut = turn.cut;
        self.compare_departure_room(current, cut)?;
        self.compare_cartridge(current, cut)?;
        if let Some(restored) = checkpoint {
            self.compare_room_checkpoint(restored, &turn, &direct)?;
        }
        let RoomFrameResult {
            fields,
            outputs,
            blackout,
        } = direct;
        #[cfg(test)]
        if fields.iter().any(|field| field.field == play_time::FIELD) {
            rows.clock_cuts.push(cut);
        }
        check.recorded(current, cut)?;
        rows.lag_work(cut, current, self.ceres_room_work(&outputs)?);
        Ok(ComparedTurn {
            turn,
            fields,
            handoff: blackout,
        })
    }

    fn ceres_room_work(
        &self,
        outputs: &played::Outputs,
    ) -> Result<lag_schedule::ModelWork, Outcome> {
        Ok(lag_schedule::ModelWork::CeresRoom {
            vram_transfers_serviced: outputs.serviced_vram.len(),
            room_load_request: match outputs.doors.load {
                Some(_) => lag_schedule::RoomLoadRequest::Requested,
                None => lag_schedule::RoomLoadRequest::NoRequest,
            },
            contents_steps: outputs.doors.contents.len(),
            doors_stepped: outputs.station.ceres_doors.len(),
            vents_live: self.view()?.state.station.actors.vents().count(),
        })
    }

    fn compare_room_checkpoint(
        &self,
        mut restored: Self,
        turn: &rows::Turn,
        direct: &RoomFrameResult,
    ) -> Result<(), Outcome> {
        let replayed = restored
            .advance_room_frame(turn, None)
            .map_err(|_| Outcome::CheckpointFailure { cut: turn.cut })?;
        restored.compare_cartridge(&turn.current, turn.cut)?;
        if &replayed != direct || !rows::Turn::is_same_room(&restored, self) {
            Err(Outcome::CheckpointFailure { cut: turn.cut })
        } else {
            Ok(())
        }
    }

    fn finish_shaft(
        &mut self,
        rows: &mut rows::Rows,
        window: rows::SeededCuts,
        held: u64,
    ) -> Result<ReplayStop, Outcome> {
        let &next = window.cuts.start();
        #[cfg(test)]
        let carried = if rows.is_proving_checkpoints() {
            let departure = played::departure::Content::from_cartridge(&self.content.assets);
            Some(tests::restored_shaft(self, &departure, next))
        } else {
            None
        };
        let departure = explosion::DepartureRun {
            window,
            checkpoints: crate::replay::index::Checkpoints::Required,
            #[cfg(test)]
            carried,
        };
        match self.production.blackout() {
            None => Ok(ReplayStop::refused(
                held,
                Outcome::Unsupported {
                    cut: Some(next),
                    dependency: "live shaft departure needs the selected cartridge".into(),
                },
            )),
            Some(_) => self.depart_shaft(rows, departure, held),
        }
    }

    fn depart_shaft(
        &mut self,
        rows: &mut rows::Rows,
        departure: explosion::DepartureRun,
        held: u64,
    ) -> Result<ReplayStop, Outcome> {
        let &next = departure.window.cuts.start();
        self.reload_room(next)?;

        let ReplayStop { held: more, stop } =
            explosion::through(&mut self.production, rows, departure)?;
        Ok(ReplayStop {
            held: held.saturating_add(more),
            stop,
        })
    }

    fn compare_cartridge(&self, record: &FrameRecord, cut: u64) -> Result<(), Outcome> {
        let Some(cartridge) = self.production.cartridge() else {
            return Ok(());
        };
        let witness = self
            .cartridge_witness
            .as_ref()
            .ok_or_else(|| data_failure(Some(cut), "played cartridge witness"))?;
        witness.compare_selection(cartridge, cut)?;
        power_on::compare_battery(
            cartridge,
            &self.played.content().cartridge_format,
            record,
            cut,
        )
    }

    fn compare_departure_room(&self, record: &FrameRecord, cut: u64) -> Result<(), Outcome> {
        let live = self.view()?;
        let Some(started) = self
            .production
            .cartridge()
            .and_then(game::production::played::front_end::Cartridge::started)
        else {
            return Ok(());
        };
        match live.state.blackout {
            None => Ok(()),
            Some(_) => explosion::carry::check_departure(&live, started, record, cut),
        }
    }

    fn room_work(&mut self, turn: &rows::Turn) -> Result<played::passage::Passing, Outcome> {
        let current = &turn.current;
        let place = turn.place.borrowed();
        let state = room(self.outgoing.as_ref().unwrap_or(&self.production))?.state;
        let doors = &state.passage.doors;
        let work = self
            .return_timing
            .room_work(doors, turn, &self.witnesses.passages)?;
        Ok(played::passage::Passing {
            timing: played::passage::Timing {
                work_begun: work.began,
                work_done: work.contents.ready,
                publishes: work.publishes,
                shaft_slide_latch: match current.nmi() {
                    Some(_) => PassagePublication::Publishes,
                    None => PassagePublication::Held,
                },
            },
            admitted: played::passage::Admitted {
                blocks: tilemap::Run::Runs,
                contents: work.contents.progress,
                enemy_tiles: work.enemy_tiles,
                shaft_background: work.shaft_background,
                audio: self.passage_audio(doors, turn)?,
                start: if state.arrival.is_preparing() {
                    self.witnesses.preparation.at(place, turn.cut)?
                } else {
                    played::arrival::Readiness::NotYet
                },
            },
        })
    }

    fn passage_audio(
        &self,
        doors: &Doors,
        turn: &rows::Turn,
    ) -> Result<played::passage::PassageAudio, Outcome> {
        let previous = &turn.previous;
        let current = &turn.current;
        let place = turn.place.borrowed();
        let service = shaft_sound::service(
            self.witnesses.shaft()?.sound(place),
            place.local_cut,
            current,
        );
        Ok(match doors {
            Doors::Passing(_) => played::passage::PassageAudio {
                service,
                sounds_sent: passage_sounds(&previous.wram)?,
                music: music_reply(&previous.wram)?,
            },
            Doors::Play => played::passage::PassageAudio::outside_passage(service),
        })
    }

    fn step(&mut self, turn: &rows::Turn) -> Result<Vec<Observation>, Outcome> {
        self.step_with_outputs(turn).map(|output| output.fields)
    }

    fn step_with_outputs(&mut self, turn: &rows::Turn) -> Result<TurnOutput, Outcome> {
        self.advance_room_frame(turn, None)
            .map(|result| TurnOutput {
                fields: result.fields,
                outputs: result.outputs,
            })
    }

    #[cfg(test)]
    fn compare_paired(
        &mut self,
        turn: &rows::Turn,
        frame: played::Frame<'_>,
        result: &game::production::RoomOutput,
    ) -> Result<(), Outcome> {
        let live = room(match &self.outgoing {
            Some(outgoing) => outgoing,
            None => &self.production,
        })?;
        if let Some(pair) = &mut self.paired_gameplay {
            let paired = pair.turn(turn.cut, frame)?;
            pair.check(&paired, &live, result)?;
        }
        Ok(())
    }

    fn report_room_inputs(
        &self,
        rows: &mut rows::Rows,
        inputs: &played::passage::Admitted,
    ) -> Result<(), Outcome> {
        let state = self.view()?.state;
        rows.admit(ROOM_TIMING, ROOM_MASKED);
        let preparing = state.arrival.is_preparing();
        if preparing {
            rows.admit(&[PREPARATION], START_MASKED);
            admit_readiness(rows, inputs.start);
        }
        if self.room.is_some() {
            rows.admit(&[ROOM_APPEARANCE, ROOM_CAMERA], &[]);
        }
        if matches!(state.passage.doors, Doors::Passing(_)) {
            rows.admit(&[PASSAGE_TIMING], &[]);
            rows.admit(ROOM_AUDIO, &[]);
        }
        if matches!(
            inputs.audio.service,
            played::passage::RoomSoundService::Ambient(_)
        ) {
            rows.admit(&[AMBIENT], &[]);
        }
        Ok(())
    }

    fn advance_room_frame(
        &mut self,
        turn: &rows::Turn,
        reporting: Option<&mut rows::Rows>,
    ) -> Result<RoomFrameResult, Outcome> {
        let before = self.view()?.state;
        let arrival_before = before.arrival;
        check_play_cut(before, turn)?;
        let doors = before.passage.doors.clone();
        let previous_shown = before.hud.shown.energy;
        let passing = self.room_work(turn)?;
        if let Some(rows) = reporting {
            self.report_room_inputs(rows, &passing.admitted)?;
        }
        let game::production::RoomOutput {
            room: outputs,
            blackout,
        } = self.room_output(turn, &doors, &passing)?;
        self.check_next_mode(turn, &outputs)?;
        let frame = Frame {
            witnesses: self.witnesses,
            previous: &turn.previous,
            current: &turn.current,
            cut: turn.cut,
            doors_before: &doors,
            passing: &passing,
            place: turn.place.borrowed(),
        };
        let mut fields = self.turn_fields(&frame, &outputs, arrival_before)?;
        self.compare_health_tail(&frame, &outputs, previous_shown)?;
        self.compare_ordinary_outputs(&frame, &outputs)?;
        self.compare_room_publications(&outputs, &frame, &mut fields)?;
        Ok(RoomFrameResult {
            fields: fields.expected,
            outputs,
            blackout,
        })
    }

    fn turn_fields(
        &mut self,
        frame: &Frame<'_>,
        outputs: &played::Outputs,
        arrival_before: played::arrival::State,
    ) -> Result<ObservationLanes<Vec<Observation>>, Outcome> {
        let still_preparing = self.view()?.state.arrival.is_preparing();
        let mut fields = if still_preparing {
            self.preparing_fields(frame.current, frame.place)?
        } else {
            self.compared(frame, outputs)?
        };
        if arrival_before.is_preparing() && !still_preparing {
            let fresh = super::progress::decode(&frame.current.wram)?;
            fields.expected.push(fresh_progress(&fresh, &fresh)?);
            fields
                .actual
                .push(fresh_progress(&fresh, self.view()?.progress)?);
        }
        Ok(fields)
    }

    fn room_output(
        &mut self,
        turn: &rows::Turn,
        doors: &Doors,
        passing: &played::passage::Passing,
    ) -> Result<game::production::RoomOutput, Outcome> {
        match &self.room {
            Some(seed) => {
                let inputs = self.room_inputs(turn, doors)?;
                let hud = hud::frame(&seed.hud, turn.controller);
                let frame = played::Frame {
                    inputs: &inputs,
                    passing,
                    hud,
                };
                let result = self.advance_room(frame, turn)?;
                #[cfg(test)]
                self.compare_paired(turn, frame, &result)?;
                Ok(result)
            }
            None => {
                let pad = turn.controller.pad();
                self.run_room(game::production::SceneFrame::Station { pad, passing }, turn)
            }
        }
    }

    fn check_next_mode(&self, turn: &rows::Turn, outputs: &played::Outputs) -> Result<(), Outcome> {
        if self.production.cartridge().is_some()
            && arrival::handoff(&turn.previous, &turn.current)? != outputs.next_mode
        {
            Err(Outcome::Difference {
                cut: turn.cut,
                field: "game-mode.active".into(),
            })
        } else {
            Ok(())
        }
    }

    fn room_inputs(&self, turn: &rows::Turn, doors: &Doors) -> Result<played::Inputs, Outcome> {
        let previous = &turn.previous;
        let current = &turn.current;
        let controller = turn.controller;
        let played::CameraFrame { time, lead_set } =
            ordinary::camera_frame(&previous.wram, &current.wram)?;
        let camera = played::CameraFrame {
            time,
            lead_set: if matches!(doors, Doors::Passing(_)) {
                None
            } else {
                lead_set
            },
        };
        let activity = player::appearance::Activity::SpecialColourTime;
        let previous_activities = super::appearance::activities(&previous.wram)?;
        let appearance = super::appearance::pose_inputs(&previous.wram)?;
        let held = self
            .room
            .as_ref()
            .ok_or_else(|| data_failure(Some(turn.cut), "expected a scoped room"))?;
        let initial_state = game::production::played::Inputs {
            parity: parity(self.view()?.clock.finished_frames),
            ..held.inputs.for_turn(appearance, camera)
        };
        let mut inputs = samus::with_physical_controls(
            &initial_state,
            &previous.wram,
            controller,
            Some(turn.cut),
        )?;
        if previous_activities.contains(activity) {
            inputs.activities.insert(activity);
        } else {
            inputs.activities.remove(activity);
        }
        Ok(inputs)
    }

    fn compare_health_tail(
        &self,
        frame: &Frame<'_>,
        outputs: &played::Outputs,
        previous_shown: u16,
    ) -> Result<(), Outcome> {
        let Some(tape) = &self.health_tail else {
            return Ok(());
        };
        if !self.witnesses.health_tail.has_sample(frame.place) {
            return Ok(());
        }
        let cut = frame.place.local_cut;
        let observed = tape
            .iter()
            .find(|entry| entry.end_cut == cut)
            .ok_or_else(|| data_failure(Some(frame.cut), "played Health tail observation"))?;
        let health = outputs
            .health
            .ok_or_else(|| data_failure(Some(frame.cut), "played Health tail output"))?;
        let crate::replay::compare::ObservationLanes {
            expected: expected_tail,
            actual: actual_tail,
        } = observed.played(self.view()?.state, health, previous_shown)?;
        compare(&expected_tail, &actual_tail).map_err(|fault| comparison_failure(frame.cut, fault))
    }

    fn compare_ordinary_outputs(
        &self,
        frame: &Frame<'_>,
        outputs: &played::Outputs,
    ) -> Result<(), Outcome> {
        let live = self.view()?;
        if self
            .witnesses
            .ordinary
            .iter()
            .any(|window| window.has(frame.place))
        {
            let expected = ordinary::expected(&frame.current.wram, &self.content.appearance)?;
            let actual = ordinary::played_observations(
                live.state,
                &self.content.appearance,
                outputs.movement.as_ref(),
            )?;
            compare(&expected, &actual).map_err(|fault| comparison_failure(frame.cut, fault))?;
        }
        self.compare_early_map(frame, outputs, live.state)
    }

    fn compare_early_map(
        &self,
        frame: &Frame<'_>,
        outputs: &played::Outputs,
        state: &game::production::played::State,
    ) -> Result<(), Outcome> {
        let Some(map) = &self.early_map else {
            return Ok(());
        };
        if !self.witnesses.early_map.window.has(frame.place) {
            return Ok(());
        }
        let cut = frame.place.local_cut;
        let position = outputs
            .early_map_position
            .ok_or_else(|| data_failure(Some(frame.cut), "played early Map position"))?;
        let expected = map.read(cut)?;
        let actual = map.played_actual(state, position, cut)?;
        compare(&expected.fields, &actual).map_err(|fault| comparison_failure(frame.cut, fault))
    }

    fn compare_room_publications(
        &self,
        outputs: &played::Outputs,
        frame: &Frame<'_>,
        fields: &mut ObservationLanes<Vec<Observation>>,
    ) -> Result<(), Outcome> {
        let live = self.view()?;
        self.opening_fields(outputs, frame, fields)?;
        shaft_native::overlay_picture::compare(frame, self, outputs, fields)?;
        room_video::compare(live.video, &live.state.station, frame, fields)?;
        if let Some(scene) = &live.state.blackout {
            super::blackout::observe::live_scene(frame.current, scene.scene(), &live, fields)?;
        }
        shaft_dust::observations(self, frame, fields)?;
        ridley_ribs::compare(*frame, live.state, &live.video.video, fields)?;
        clock_fields(outputs, frame, &live, fields)
    }

    fn opening_fields(
        &self,
        outputs: &played::Outputs,
        frame: &Frame<'_>,
        ObservationLanes { expected, actual }: &mut ObservationLanes<Vec<Observation>>,
    ) -> Result<(), Outcome> {
        let live = self.view()?;
        let front_end = self.witnesses.front_end()?;
        if let Some(published) = front_end.hud_publication(frame.place) {
            use witnesses::HudPublication;
            let publication = match outputs.opening_hud {
                Some(_) => HudPublication::Published,
                None => HudPublication::Held,
            };
            expected.insert(0, published.observation()?);
            actual.push(publication.observation()?);
        }
        if let PictureScope::Fight(cursor) = self.picture_scope {
            let ObservationLanes {
                expected: native,
                actual: model,
            } = fight_picture::observations(
                frame.current,
                cursor,
                &live.video.video,
                outputs.station.attached_ridley_door.as_ref(),
            )?;
            expected.extend(native);
            actual.extend(model);
        }
        Ok(())
    }

    fn advance_room(
        &mut self,
        frame: played::Frame<'_>,
        turn: &rows::Turn,
    ) -> Result<game::production::RoomOutput, Outcome> {
        self.run_room(
            game::production::SceneFrame::Played(game::production::RoomCut {
                frame,
                pictures: played::RoomDisplay::Encode,
                language: Some(self.language),
            }),
            turn,
        )
    }

    fn run_room(
        &mut self,
        input: game::production::SceneFrame<'_>,
        turn: &rows::Turn,
    ) -> Result<game::production::RoomOutput, Outcome> {
        use game::production::SceneOutputs;
        let cut = turn.cut;
        let unsupported = |fault: game::production::ProductionFault| Outcome::Unsupported {
            cut: Some(cut),
            dependency: format!("played frame {}", crate::replay::failure_text(&fault)),
        };
        let before_blackout = self.view()?.state.blackout.is_none();
        let output = self.production.advance(input.into()).map_err(unsupported)?;
        self.outgoing = output.outgoing;
        let Some(SceneOutputs::Played(played)) = output.scene else {
            return Err(Outcome::CheckpointFailure { cut });
        };
        if before_blackout {
            self.check_blackout_entry(turn)?;
        }
        Ok(*played)
    }

    fn check_blackout_entry(&self, turn: &rows::Turn) -> Result<(), Outcome> {
        match &self.view()?.state.blackout {
            Some(scene) => {
                super::blackout::observe::check_entry(&turn.previous, scene.ordinary(), turn.cut)
            }
            None => Ok(()),
        }
    }

    fn preparing_fields(
        &self,
        current: &FrameRecord,
        place: RowLocation<&str>,
    ) -> Result<ObservationLanes<Vec<Observation>>, Outcome> {
        let live = self.view()?;
        let mut expected = arrival::expected(&current.wram, arrival::CountObservation::Omitted)?;
        expected.push(frame::random_observation(frame::random(&current.wram)?));
        let mut actual = arrival::actual(live.state.arrival);
        actual.push(frame::random_observation(live.clock.random));
        expected.extend(frame::expected(&current.wram)?);
        actual.extend(frame::actual(live.clock));
        if self.witnesses.front_end()?.is_hud_visible(place) {
            expected.extend(hud::parts(super::hud::native_fields(&current.wram)?));
            expected.extend(hud::countdown(super::hud::countdown_origin(
                &current.wram,
            )?)?);
            actual.extend(hud::parts(super::hud::state_fields(&live.state.hud)?));
            actual.extend(hud::countdown(live.state.hud.countdown)?);
        }
        Ok(ObservationLanes { expected, actual })
    }

    fn expected(&self, frame: &Frame<'_>) -> Result<Vec<Observation>, Outcome> {
        let wram = &frame.current.wram;
        let finished = is_finished(frame.current);
        let mut fields = samus::expected(&frame.previous.wram, wram, &self.content.appearance)?;
        fields.extend(camera::expected(wram)?);
        let shaft_elevator = shaft_native::elevator_lock(frame)?;
        let passing = match shaft_elevator {
            shaft_native::ElevatorAtStart::Locked => passage::Observed::Playing,
            shaft_native::ElevatorAtStart::Unlocked => passage::observed(wram)?,
        };
        fields.push(passage::observation(passing)?);
        let load = platform::room_load_left(frame.current)?;
        fields.push(frame::random_observation(frame::random(wram)?));
        if finished && load.is_none() {
            self.expected_station(wram, &mut fields)?;
        }
        fields.extend(shaft::expected(wram, shaft_elevator)?);
        fields.extend(health::parts(&health_tail::decode(wram, None)?)?);
        if frame.is_hud_settled() {
            fields.extend(hud::settled(super::hud::native_fields(wram)?, load));
            fields.extend(hud::countdown(super::hud::countdown_origin(wram)?)?);
        }
        fields.extend(frame::expected(wram)?);
        if shaft_elevator == shaft_native::ElevatorAtStart::Unlocked {
            fields.extend(arrival::expected(
                wram,
                arrival::counted(self.view()?.state.arrival),
            )?);
        }
        Ok(fields)
    }

    fn actual(&self, frame: &Frame<'_>) -> Result<Vec<Observation>, Outcome> {
        let live = self.view()?;
        let state = live.state;
        let current = frame.current;
        let load = platform::room_load_left(current)?;
        let mut fields = samus::actual(&state.samus, &self.content.appearance)?;
        fields.extend(camera::initial(&state.camera));
        fields.push(passage::observation(match state.passage.doors {
            Doors::Passing(_) => passage::Observed::Passing,
            Doors::Play => passage::Observed::Playing,
        })?);
        fields.push(frame::random_observation(live.clock.random));
        if is_finished(current) && load.is_none() {
            self.actual_station(state, &mut fields)?;
        }
        fields.extend(shaft::actual(
            &state.station.pad_cover,
            &self.played.content().pad_program,
        )?);
        fields.extend(health::parts(&state.health)?);
        if frame.is_hud_settled() {
            fields.extend(hud::settled(super::hud::state_fields(&state.hud)?, load));
            fields.extend(hud::countdown(state.hud.countdown)?);
        }
        fields.extend(frame::actual(live.clock));
        fields.extend(arrival::actual(state.arrival));
        Ok(fields)
    }

    fn expected_station(&self, wram: &[u8], fields: &mut Vec<Observation>) -> Result<(), Outcome> {
        fields.extend(ceres_doors::expected(wram)?);
        if !Self::is_retiring_return(self.view()?.state) {
            fields.extend(ridley::expected(wram, &self.played.content().ridley)?);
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
        fields.extend(ceres_doors::actual(
            station,
            &self.played.content().door_program,
        )?);
        if !Self::is_retiring_return(state) {
            fields.extend(ridley::actual(station, &self.played.content().ridley)?);
        }
        fields.push(steam::station(
            station,
            &self.played.content().vent_content.programs,
        )?);
        Ok(())
    }

    fn is_retiring_return(state: &played::State) -> bool {
        state.passage.held() == Some(data::assets::world::doorways::ridley::TO_ESCAPE_58)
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
    ) -> Result<ObservationLanes<Vec<Observation>>, Outcome> {
        let live = self.view()?;
        let &Frame {
            previous, current, ..
        } = frame;
        let mut fields = ObservationLanes {
            expected: self.expected(frame)?,
            actual: self.actual(frame)?,
        };
        colours::compare_publication(current, &live.video.video.memory.cgram, frame.cut)?;
        self.population_fields(frame, &mut fields)?;
        shaft_actor_fields(frame, outputs, &live, &mut fields)?;
        hud_fields(frame, outputs, &live, &mut fields)?;
        if is_finished(current) {
            self.ridley_fields(frame, outputs, &mut fields)?;
            fields.expected.extend(quake::expected(
                previous,
                current,
                quake::FrontLayer::for_outputs(outputs),
            )?);
            fields
                .actual
                .extend(quake::actual(self.view()?.state, outputs.quake)?);
        }
        self.warning_fields(frame, outputs, &mut fields)?;
        Ok(fields)
    }

    fn ridley_fields(
        &self,
        frame: &Frame<'_>,
        outputs: &played::Outputs,
        fields: &mut ObservationLanes<Vec<Observation>>,
    ) -> Result<(), Outcome> {
        let live = self.view()?;
        ridley_contact_fields(frame, outputs, fields)?;
        if !Self::is_retiring_return(live.state) {
            ridley_retreat_fields(frame, outputs, &live, fields)?;
        }
        let actual = &mut fields.actual;
        if live.state.station.actors.warning().is_some() {
            actual.push(contact::actual("ridley.tail.hit", None)?);
        }
        let Some(run) = &outputs.station.ridley else {
            return Ok(());
        };
        actual.extend(ridley::retreat::actual(live.state, Some(run))?);
        actual.push(contact::actual("ridley.tail.hit", run.hit)?);
        if let Some(places) = &run.tail_places {
            actual.extend(ridley::places(places));
        }
        Ok(())
    }

    fn population_fields(
        &self,
        frame: &Frame<'_>,
        fields: &mut ObservationLanes<Vec<Observation>>,
    ) -> Result<(), Outcome> {
        let live = self.view()?;
        haze_fields(frame, &live, fields)?;
        let load = platform::room_load_left(frame.current)?;
        self.retiring_fields(frame, load, fields)?;
        let shaft = frame.witnesses.shaft()?;
        if shaft.entry.has(frame.place) {
            self.shaft_entry_fields(frame, shaft, fields)?;
            self.partial_shaft_fields(frame, load, fields)
        } else {
            Ok(())
        }
    }

    fn retiring_fields(
        &self,
        frame: &Frame<'_>,
        load: Option<platform::RoomLoadLeft>,
        ObservationLanes { expected, actual }: &mut ObservationLanes<Vec<Observation>>,
    ) -> Result<(), Outcome> {
        if Self::is_retiring_return(self.view()?.state) && load.is_none() {
            self.retiring_return_fields(frame, expected, actual)?;
        }
        Ok(())
    }

    fn retiring_return_fields(
        &self,
        frame: &Frame<'_>,
        expected: &mut Vec<Observation>,
        actual: &mut Vec<Observation>,
    ) -> Result<(), Outcome> {
        let live = self.view()?;
        let current = frame.current;
        if !is_finished(current) {
            expected.extend(ceres_doors::expected(&current.wram)?);
            actual.extend(ceres_doors::actual(
                &live.state.station,
                &self.played.content().door_program,
            )?);
        }
        expected.push(ridley::placement(&current.wram)?);
        actual.push(ridley::placed(live.state.station.actors.last_ridley())?);
        Ok(())
    }

    fn shaft_entry_fields(
        &self,
        frame: &Frame<'_>,
        shaft: &witnesses::shaft::Shaft,
        ObservationLanes { expected, actual }: &mut ObservationLanes<Vec<Observation>>,
    ) -> Result<(), Outcome> {
        let live = self.view()?;
        let current = frame.current;
        expected.extend(super::shaft_entry::expected(current)?);
        let room = &live.state.passage.room;
        actual.extend(super::shaft_entry::fields(
            &room.entry,
            &room.blocks.cells,
            &self.played.content().loader.slope_shapes,
            &crate::ppu::registers(&current.ppu),
        )?);
        let ObservationLanes {
            expected: native,
            actual: published,
        } = super::shaft_entry::affine_publication(current, &live.video.video.committed)?;
        expected.push(native);
        actual.push(published);
        let cut = frame.place.local_cut;
        let ready =
            platform::ready_shaft_background(&shaft.background, live.state.room_tiles, cut)?;
        platform::compare_shaft_background(ready, live.video, current, cut)
    }

    fn partial_shaft_fields(
        &self,
        frame: &Frame<'_>,
        load: Option<platform::RoomLoadLeft>,
        fields: &mut ObservationLanes<Vec<Observation>>,
    ) -> Result<(), Outcome> {
        let ObservationLanes { expected, actual } = fields;
        let live = self.view()?;
        let current = frame.current;
        if !is_finished(current) && load.is_none() {
            expected.extend(ceres_doors::expected(&current.wram)?);
            actual.extend(ceres_doors::actual(
                &live.state.station,
                &self.played.content().door_program,
            )?);
            expected.push(steam::expected(&current.wram)?);
            actual.push(steam::station(
                &live.state.station,
                &self.played.content().vent_content.programs,
            )?);
        }
        Ok(())
    }

    fn warning_fields(
        &mut self,
        frame: &Frame<'_>,
        outputs: &played::Outputs,
        fields: &mut ObservationLanes<Vec<Observation>>,
    ) -> Result<(), Outcome> {
        let ObservationLanes { expected, actual } = fields;
        let live = room(self.outgoing.as_ref().unwrap_or(&self.production))?;
        if live.state.station.actors.warning().is_some()
            && is_finished(frame.current)
            && matches!(
                frame.doors_before,
                Doors::Play
                    | Doors::Passing(rooms::doors::Passage {
                        phase: rooms::doors::Phase::Quieting { .. },
                        ..
                    })
            )
        {
            let ObservationLanes {
                expected: warning_expected,
                actual: warning_actual,
            } = self.warning_picture.checked(frame, &live, outputs)?;
            expected.extend(warning_expected);
            actual.extend(warning_actual);
        }
        if live.state.station.actors.warning().is_some() {
            let clock = self.warning_picture.clock(frame, live.video)?;
            expected.extend(clock.expected);
            actual.extend(clock.actual);
        }
        Ok(())
    }
}

fn fresh_progress(expected: &Progress, actual: &Progress) -> Result<Observation, Outcome> {
    #[derive(serde::Serialize)]
    enum FreshProgress {
        Matches,
        Different,
    }
    let progress = if expected == actual {
        FreshProgress::Matches
    } else {
        FreshProgress::Different
    };
    Observation::encoded("progress.fresh-file", &progress)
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
fn test_repository_root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[cfg(test)]
struct RoomTurnCursor {
    previous: oracle_record::FrameRecord,
    controller: Controller,
}

#[cfg(test)]
impl RoomTurnCursor {
    const fn new(previous: oracle_record::FrameRecord, controller: Controller) -> Self {
        Self {
            previous,
            controller,
        }
    }

    fn seeded(previous: oracle_record::FrameRecord) -> Result<Self, Outcome> {
        let controller = seed_controller(&previous)?;
        Ok(Self::new(previous, controller))
    }

    fn turn(
        &self,
        current: oracle_record::FrameRecord,
        cut: u64,
        place: RowLocation<String>,
    ) -> rows::Turn {
        rows::Turn {
            controller: self.controller,
            previous: self.previous.clone(),
            current,
            cut,
            place,
        }
    }

    fn finish(&mut self, current: oracle_record::FrameRecord) {
        self.controller = self.controller.read(&current);
        self.previous = current;
    }
}

#[cfg(test)]
pub(crate) mod tests;

#[cfg(test)]
pub(crate) struct AuthoredPlay {
    pub(crate) seed: played::State,
    pub(crate) clock: played::frame::State,
    pub(crate) content: played::Content,
    pub(crate) rules: played::Rules,
    pub(crate) seed_input: game::production::played::Inputs,
    pub(crate) hud: played::HudFrame,
}

#[cfg(test)]
pub(crate) fn authored_play() -> AuthoredPlay {
    let sources = tests::sources();
    let lock = read_lock(&sources).unwrap();
    let mut rows = open_rows(&sources, &lock, "chain-any-0009-DFD7").unwrap();
    let content = ordinary::Content::load(&sources.rom).unwrap();
    let seed = rows.record(0).unwrap();
    let witnesses = witnesses::indexed().unwrap();
    let run = Run::from_record(&seed, &content, &witnesses).unwrap();
    let hud = hud::frame(
        &run.room.as_ref().unwrap().hud,
        seed_controller(&seed).unwrap(),
    );
    let live = run.view().unwrap();
    AuthoredPlay {
        seed: live.state.clone(),
        clock: live.clock,
        content: run.played.content().clone(),
        rules: run.played.rules().clone(),
        seed_input: run
            .room
            .as_ref()
            .unwrap()
            .inputs
            .at_seed(&seed.wram)
            .unwrap(),
        hud,
    }
}
