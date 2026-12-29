#![cfg(test)]

use core::num::Wrapping;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use render::{Colour, PALETTE_SLOTS, Palette, Palettes};
use rooms::doors::{
    Activity, Arrival, Axis, ColourGroup, CompletionRefusal, ContentsOpportunity, ContentsProgress,
    Door, DoorCell, Doors, Exports, FadeTime, Finishing, FrameOfPlay, HerSound, Inputs, Leads,
    Passage, PassageLineEffects, PassageMiniMap, PassagePublication, PassageSoundPermission,
    PassageSounds, PassageTimer, PassageWork, Phase, RoomLoadCompletion, RoomMusic, Rules, Scene,
    SlideScreen, StepParts, WorkFrames,
};
use serde::Deserialize;
use serde::de::{IgnoredAny, MapAccess, Visitor};
use sound::{
    CueId, EffectOffer, MusicAdmission, MusicChange, MusicHeard, MusicPasses, MusicPlace,
    MusicReply, MusicRequest, MusicSet, MusicTrack, MusicTrackSelection, MusicWaiting,
};
use types::{Cell, DoorwayId, Fixed, Heading, Pair, Parts, Position, Px, Set, Touch, Way};

const UNNAMED_DOOR: Door = Door {
    doorway: DoorwayId(1),
    items_dark: rooms::doors::ItemVisibility::Visible,
};
const UNNAMED_DOOR_RECORD: DoorRecord = door_record(UNNAMED_DOOR);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    vector: vector_file::NonEmpty<Vector>,
    contents_step: vector_file::NonEmpty<ContentsStep>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    #[serde(rename = "source")]
    _source: Source,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    continues: Option<String>,
    rules: Option<RulesRecord>,
    complete_load: Option<Vec<MusicRequest>>,
    before: PassageRecord,
    her: Position,
    seen: Pair<Px>,
    camera: Position,
    #[serde(default)]
    colours: Vec<ColourRecord>,
    #[serde(default)]
    inputs: InputsRecord,
    after: AfterRecord,
}

#[derive(Deserialize)]
enum Source {
    #[serde(rename = "constructed")]
    Constructed,
}

#[derive(Deserialize, Debug, PartialEq, Eq, Clone)]
#[serde(deny_unknown_fields)]
struct PassageRecord {
    phase: PhaseName,
    asked: Option<rooms::doors::SilenceRequest>,
    t: Option<FadeTime>,
    n: Option<u8>,
    started: Option<rooms::doors::ArrivalMusic>,
    placed: Option<rooms::doors::ArrivalPlacement>,
    arrival: Option<ArrivalRecord>,
    slide: Option<u16>,
    door: Option<DoorRecord>,
    contents: Option<ContentsName>,
    pending_music: Option<Vec<MusicRequest>>,
}

#[derive(Deserialize, Debug, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "kebab-case")]
enum ContentsName {
    BeforeSet,
    RoomSet,
    Population,
}

const fn contents(name: Option<ContentsName>) -> ContentsProgress {
    match name {
        None | Some(ContentsName::BeforeSet) => ContentsProgress::BeforeSet,
        Some(ContentsName::RoomSet) => ContentsProgress::RoomSet,
        Some(ContentsName::Population) => ContentsProgress::Population,
    }
}

#[derive(Deserialize, Debug, PartialEq, Eq, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct DoorRecord {
    doorway: DoorwayId,
    items_dark: rooms::doors::ItemVisibility,
}

impl PassageRecord {
    const fn named(phase: PhaseName) -> Self {
        Self {
            phase,
            asked: None,
            t: None,
            n: None,
            started: None,
            placed: None,
            arrival: None,
            slide: None,
            door: None,
            contents: None,
            pending_music: None,
        }
    }

    fn phase_with_door(&self) -> Self {
        let door = if self.phase == PhaseName::Play {
            self.door
        } else {
            self.door.or(Some(UNNAMED_DOOR_RECORD))
        };
        Self {
            door,
            contents: None,
            pending_music: None,
            ..self.clone()
        }
    }

    fn pending_music(&self) -> Vec<MusicRequest> {
        self.pending_music.clone().unwrap_or_default()
    }
}

#[derive(Deserialize, Debug, PartialEq, Eq, Clone, Copy)]
enum PhaseName {
    Arriving,
    BeforeTheSlide,
    Brightening,
    Darkening,
    Landing,
    Music,
    Play,
    Quieting,
    Squaring,
}

#[derive(Deserialize, Debug, PartialEq, Eq, Clone)]
#[serde(deny_unknown_fields)]
struct ArrivalRecord {
    way: Heading,
    view: Pair<Px>,
    speed: Option<Fixed>,
    spawn: Option<Position>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RulesRecord {
    steps: Option<u8>,
    slide: Option<SlideRecord>,
    speeds: Option<SpeedsRecord>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SlideRecord {
    step: Option<u16>,
    across: Option<u16>,
    down_up: Option<u16>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SpeedsRecord {
    across: Option<Fixed>,
    down_up: Option<Fixed>,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct ColourRecord {
    now: Colour,
    goal: Colour,
    group: GroupName,
    after: GoalRecord,
}

#[derive(Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
enum GroupName {
    Icon,
    Lit,
    Other,
    Timer,
    Visor,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct InputsRecord {
    #[serde(default)]
    reached: Vec<ReachRecord>,
    #[serde(default)]
    doors: Vec<DoorCellRecord>,
    here_dark: Option<rooms::doors::ItemVisibility>,
    turn_ready: Option<PassageWork>,
    publishes: Option<PassagePublication>,
    sounds_sent: Option<PassageSounds>,
    music: Option<MusicReplyRecord>,
    room_music: Option<RoomMusicRecord>,
    timer: Option<PassageTimer>,
    doorway: Option<ArrivalRecord>,
    contents: Option<ContentsName>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MusicReplyRecord {
    waiting: Option<MusicWaiting>,
    set: Option<CurrentSet>,
    track: Option<MusicHeard>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RoomMusicRecord {
    set: Option<MusicSet>,
    track: Option<MusicHeard>,
}

#[derive(Deserialize)]
enum CurrentSet {
    Named(MusicSet),
    None,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReachRecord {
    cell: [u16; 2],
    way: Way,
    #[serde(rename = "through")]
    _through: Option<[u16; 2]>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DoorCellRecord {
    cell: [u16; 2],
    leads: Leads,
}

#[derive(Debug, Deserialize)]
enum LoadCompletion {
    Completed,
    Refused,
}

#[derive(Deserialize)]
struct AfterRecord {
    #[serde(flatten)]
    passage: PassageRecord,
    completed_load: Option<LoadCompletion>,
    her: Position,
    seen: Pair<Px>,
    camera: Position,
    runs: Vec<RunName>,
    load: Option<u16>,
    lines_end: Option<PassageLineEffects>,
    sounds: Vec<SoundName>,
    #[serde(default)]
    music: Vec<MusicRequest>,
    her_sounds: Vec<HerSoundName>,
    finished: rooms::doors::PassagePublication,
    restart: CountRestart,
    screen: Option<ScreenName>,
    minimap_on: Option<PassageMiniMap>,
    #[serde(flatten)]
    unknown: UnknownKeys,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct GoalRecord {
    now: Colour,
    goal: Colour,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum RunName {
    Blocks,
    Drawn,
    Enemies,
    Projectiles,
    Tiles,
    Timer,
}

#[derive(Deserialize, Clone, Copy)]
enum SoundName {
    #[serde(rename = "held")]
    Held,
    #[serde(rename = "let through")]
    LetThrough,
    #[serde(rename = "silence")]
    Silence,
}

#[derive(Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
enum HerSoundName {
    #[serde(rename = "at the door")]
    AtTheDoor,
    #[serde(rename = "spin again")]
    SpinAgain,
}

#[derive(Deserialize, Clone, Copy)]
enum ScreenName {
    Front,
    Sprites,
}

fn ps_text(value: Fixed) -> String {
    format!("{:04X}.{:04X}", value.pixel().0, value.sub())
}

const fn arrival(record: &ArrivalRecord) -> Arrival {
    Arrival {
        way: record.way,
        view: record.view,
        speed: record.speed,
        spawn: record.spawn,
        escape_route: rooms::doors::EscapeRoute::Elsewhere,
    }
}

const fn arrival_record(arrival: Arrival) -> ArrivalRecord {
    ArrivalRecord {
        way: arrival.way,
        view: arrival.view,
        speed: arrival.speed,
        spawn: arrival.spawn,
    }
}

fn needed<T>(field: Option<T>, phase: PhaseName, name: &str) -> T {
    field
        .ok_or_else(|| format!("{phase:?} needs {name}"))
        .expect("the phase's field is present")
}

fn phase(record: &PassageRecord) -> Option<Phase> {
    let t = || needed(record.t, record.phase, "t");
    let n = || needed(record.n, record.phase, "n");
    match record.phase {
        PhaseName::Play => None,
        PhaseName::Arriving => Some(Phase::Arriving {
            placed: needed(record.placed, record.phase, "placed"),
            n: WorkFrames::new(n()).expect("n is 0 to 2"),
        }),
        PhaseName::BeforeTheSlide => Some(Phase::BeforeTheSlide(
            WorkFrames::new(n()).expect("n is 0 to 2"),
        )),
        PhaseName::Brightening => Some(Phase::Brightening(t())),
        PhaseName::Darkening => Some(Phase::Darkening(t())),
        PhaseName::Landing => Some(Phase::Landing(WorkFrames::new(n()).expect("n is 0 to 1"))),
        PhaseName::Music => Some(Phase::Music {
            started: needed(record.started, record.phase, "started"),
        }),
        PhaseName::Quieting => Some(Phase::Quieting {
            asked: needed(record.asked, record.phase, "asked"),
        }),
        PhaseName::Squaring => Some(Phase::Squaring),
    }
}

fn passage_doors(record: &PassageRecord) -> Doors {
    let Some(phase) = phase(record) else {
        return Doors::Play;
    };
    Doors::Passing(Passage {
        phase,
        door: door(record.door.unwrap_or(UNNAMED_DOOR_RECORD)),
        arrival: record.arrival.as_ref().map(arrival),
        slide_frames: record.slide.unwrap_or(0),
        contents: contents(record.contents),
        pending_music: record.pending_music(),
        pending_draws: 0,
    })
}

fn doors(record: &PassageRecord) -> Doors {
    let doors = passage_doors(record);
    assert_eq!(
        record_of(&doors),
        record.phase_with_door(),
        "a key its phase doesn't carry"
    );
    if doors == Doors::Play {
        assert_eq!(record.contents, None, "play holds no passage progress");
        assert_eq!(record.pending_music, None, "play holds no passage progress");
    }
    doors
}

fn second_place_track() -> MusicHeard {
    MusicHeard::Track(MusicTrackSelection::Place(MusicPlace::new(2).unwrap()))
}

fn passage_of(doors: &Doors) -> Option<&Passage> {
    match doors {
        Doors::Passing(passage) => Some(passage),
        Doors::Play => None,
    }
}

const fn door(record: DoorRecord) -> Door {
    Door {
        doorway: record.doorway,
        items_dark: record.items_dark,
    }
}

const fn door_record(door: Door) -> DoorRecord {
    DoorRecord {
        doorway: door.doorway,
        items_dark: door.items_dark,
    }
}

fn phase_record(phase: Phase) -> PassageRecord {
    match phase {
        Phase::Arriving { placed, n } => PassageRecord {
            placed: Some(placed),
            n: Some(n.get()),
            ..PassageRecord::named(PhaseName::Arriving)
        },
        Phase::BeforeTheSlide(n) => PassageRecord {
            n: Some(n.get()),
            ..PassageRecord::named(PhaseName::BeforeTheSlide)
        },
        Phase::Brightening(t) => PassageRecord {
            t: Some(t),
            ..PassageRecord::named(PhaseName::Brightening)
        },
        Phase::Darkening(t) => PassageRecord {
            t: Some(t),
            ..PassageRecord::named(PhaseName::Darkening)
        },
        Phase::Landing(n) => PassageRecord {
            n: Some(n.get()),
            ..PassageRecord::named(PhaseName::Landing)
        },
        Phase::Music { started } => PassageRecord {
            started: Some(started),
            ..PassageRecord::named(PhaseName::Music)
        },
        Phase::Quieting { asked } => PassageRecord {
            asked: Some(asked),
            ..PassageRecord::named(PhaseName::Quieting)
        },
        Phase::Squaring => PassageRecord::named(PhaseName::Squaring),
    }
}

fn record_of(doors: &Doors) -> PassageRecord {
    match doors {
        Doors::Play => PassageRecord::named(PhaseName::Play),
        Doors::Passing(passage) => PassageRecord {
            door: Some(door_record(passage.door)),
            arrival: passage.arrival.map(arrival_record),
            slide: Some(passage.slide_frames).filter(|&frames| frames > 0),
            ..phase_record(passage.phase)
        },
    }
}

fn rules(record: Option<&RulesRecord>) -> Rules {
    let reference = Rules::default();
    let Some(recorded) = record else {
        return reference;
    };
    let slide = recorded.slide.as_ref();
    let speeds = recorded.speeds.as_ref();
    let Rules {
        fade_steps,
        slide_step,
        ..
    } = reference;
    Rules {
        fade_steps: recorded.steps.unwrap_or(fade_steps),
        slide_step: match slide.and_then(|motion| motion.step) {
            Some(step) => Wrapping(step),
            None => slide_step,
        },
        slide_length: reference.slide_length.map(|axis, fallback| match axis {
            Axis::Across => slide.and_then(|motion| motion.across).unwrap_or(fallback),
            Axis::DownUp => slide.and_then(|motion| motion.down_up).unwrap_or(fallback),
        }),
        carry_speed: reference.carry_speed.map(|axis, fallback| match axis {
            Axis::Across => speeds.and_then(|speed| speed.across).unwrap_or(fallback),
            Axis::DownUp => speeds.and_then(|speed| speed.down_up).unwrap_or(fallback),
        }),
    }
}

const fn group(name: GroupName) -> ColourGroup {
    match name {
        GroupName::Icon => ColourGroup::Icon,
        GroupName::Lit => ColourGroup::Lit,
        GroupName::Other => ColourGroup::Other,
        GroupName::Timer => ColourGroup::Timer,
        GroupName::Visor => ColourGroup::Visor,
    }
}

fn palettes(colours: &[ColourRecord]) -> Palettes {
    assert_eq!(
        colours.get(PALETTE_SLOTS),
        None,
        "more colours than the screen has"
    );
    let unset = std::iter::repeat(Colour::BLACK);
    let current = colours.iter().map(|record| record.now).chain(unset.clone());
    let target = colours.iter().map(|record| record.goal).chain(unset);
    Palettes {
        current: Palette::try_from(Vec::from_iter(current.take(PALETTE_SLOTS)))
            .expect("a palette's colours"),
        target: Palette::try_from(Vec::from_iter(target.take(PALETTE_SLOTS)))
            .expect("a palette's colours"),
    }
}

struct PlayRecords {
    reached: Vec<Touch>,
    door_cells: Vec<DoorCell>,
    music_reply: MusicReply,
    room_music: RoomMusic,
}

const fn cell([x, y]: [u16; 2]) -> Cell {
    Pair { x, y }
}

impl PlayRecords {
    fn of(record: &InputsRecord) -> Self {
        Self {
            reached: record
                .reached
                .iter()
                .map(|reach| Touch {
                    cell: cell(reach.cell),
                    way: reach.way,
                })
                .collect(),
            door_cells: record
                .doors
                .iter()
                .map(|door| DoorCell {
                    cell: cell(door.cell),
                    leads: door.leads,
                })
                .collect(),
            music_reply: music_reply(record.music.as_ref()),
            room_music: room_music(record.room_music.as_ref()),
        }
    }

    fn inputs(&self, record: &InputsRecord, groups: [ColourGroup; PALETTE_SLOTS]) -> Inputs<'_> {
        Inputs {
            play: FrameOfPlay {
                reached: &self.reached,
                door_cells: &self.door_cells,
                here_dark: record
                    .here_dark
                    .unwrap_or(rooms::doors::ItemVisibility::Visible),
            },
            turn_ready: record.turn_ready.unwrap_or(PassageWork::Ready),
            publishes: record.publishes.unwrap_or(PassagePublication::Publishes),
            sounds_sent: record.sounds_sent.unwrap_or(PassageSounds::Sent),
            timer_running: record.timer.unwrap_or(PassageTimer::Dormant),
            doorway: record.doorway.as_ref().map(arrival),
            groups,
            music_reply: &self.music_reply,
            room_music: &self.room_music,
            contents: contents(record.contents),
            escape: rooms::doors::EscapeContext::NoEscape,
        }
    }
}

fn music_reply(record: Option<&MusicReplyRecord>) -> MusicReply {
    let set = match record.and_then(|reply| reply.set.as_ref()) {
        Some(CurrentSet::Named(name)) => Some(name.clone()),
        Some(CurrentSet::None) => None,
        None => Some(MusicSet::new(Cow::Borrowed("Station"))),
    };
    MusicReply {
        waiting: record
            .and_then(|reply| reply.waiting)
            .unwrap_or(MusicWaiting::Ready),
        set,
        track: match record.and_then(|reply| reply.track.clone()) {
            Some(track) => track,
            None => second_place_track(),
        },
    }
}

fn room_music(record: Option<&RoomMusicRecord>) -> RoomMusic {
    RoomMusic {
        set: record.and_then(|room| room.set.clone()),
        track: record.and_then(|room| room.track.clone()),
    }
}

fn runs(names: &[RunName]) -> Set<Activity> {
    names
        .iter()
        .map(|name| match name {
            RunName::Blocks => Activity::Blocks,
            RunName::Drawn => Activity::Drawn,
            RunName::Enemies => Activity::Enemies,
            RunName::Projectiles => Activity::Projectiles,
            RunName::Tiles => Activity::Tiles,
            RunName::Timer => Activity::Timer,
        })
        .collect()
}

struct SoundExpectations {
    offer: Option<EffectOffer>,
    permission: Option<PassageSoundPermission>,
}

impl SoundExpectations {
    fn of(names: &[SoundName]) -> Self {
        let offer = names.iter().find_map(|name| match name {
            SoundName::Silence => Some(EffectOffer::usual(CueId::BackgroundSilence)),
            SoundName::Held | SoundName::LetThrough => None,
        });
        let permission = names.iter().rev().find_map(|name| match name {
            SoundName::Held => Some(PassageSoundPermission::Hold),
            SoundName::LetThrough => Some(PassageSoundPermission::Release),
            SoundName::Silence => None,
        });
        Self { offer, permission }
    }
}

fn her_sound(names: &[HerSoundName]) -> Option<HerSound> {
    assert_eq!(
        names.get(1),
        None,
        "at most one request to her sounds a frame"
    );
    names.first().map(|&name| match name {
        HerSoundName::AtTheDoor => HerSound::AtTheDoor,
        HerSoundName::SpinAgain => HerSound::SpinAgain,
    })
}

fn finishing(after: &AfterRecord) -> Finishing {
    use rooms::doors::PassagePublication::{Held, Publishes};

    let screen = after.screen.map(|name| match name {
        ScreenName::Front => SlideScreen::Front,
        ScreenName::Sprites => SlideScreen::Sprites,
    });
    let finishing = match (after.finished, after.restart, screen) {
        (Held, CountRestart::Continues, None) => Some(Finishing::Overrun),
        (Publishes, CountRestart::Continues, None) => Some(Finishing::Finished),
        (Publishes, CountRestart::Restarts, Some(published)) => {
            Some(Finishing::Restarts(published))
        }
        _ => None,
    };
    assert_ne!(
        finishing, None,
        "finished, restart and screen don't agree: ({:?}, {:?}, {:?})",
        after.finished, after.restart, screen
    );
    finishing.expect("the finishing fields agree")
}

#[derive(Debug, PartialEq, Eq)]
struct PassageStart {
    doors: Doors,
    scene: Scene,
}

impl Vector {
    fn start(&self) -> PassageStart {
        PassageStart {
            doors: doors(&self.before),
            scene: Scene {
                her: self.her,
                seen: self.seen,
                camera: self.camera,
                palettes: palettes(&self.colours),
            },
        }
    }

    fn play(&self) -> PlayRecords {
        PlayRecords::of(&self.inputs)
    }

    fn groups(&self) -> [ColourGroup; PALETTE_SLOTS] {
        let slot_groups = self
            .colours
            .iter()
            .map(|record| group(record.group))
            .chain(std::iter::repeat(ColourGroup::Other))
            .take(PALETTE_SLOTS);
        Vec::from_iter(slot_groups)
            .try_into()
            .expect("a group for each palette slot")
    }

    fn step_alone(&self, PassageStart { doors, scene }: PassageStart) -> Exports {
        let play = self.play();
        doors.step(
            scene,
            &play.inputs(&self.inputs, self.groups()),
            &rules(self.rules.as_ref()),
        )
    }

    fn step(&self, start: PassageStart) -> Stepped {
        let mut exports = self.step_alone(start);
        let completed_load =
            self.complete_load
                .as_deref()
                .map(|requests| match complete(&mut exports, requests) {
                    Ok(()) => LoadCompletion::Completed,
                    Err(_) => LoadCompletion::Refused,
                });
        Stepped {
            exports,
            completed_load,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum NotCompleted {
    NotAsked,
    Refused(CompletionRefusal),
}

fn complete(exports: &mut Exports, requests: &[MusicRequest]) -> Result<(), NotCompleted> {
    let pending = exports.room_load().ok_or(NotCompleted::NotAsked)?;
    let completion = RoomLoadCompletion {
        doorway: pending.doorway(),
        placement_music: requests.to_vec(),
        pending_draws: 0,
    };
    pending
        .loaded(Some(completion))
        .map_err(NotCompleted::Refused)
}

struct Stepped {
    exports: Exports,
    completed_load: Option<LoadCompletion>,
}

impl Stepped {
    fn carried(self) -> PassageStart {
        let StepParts { doors, scene, .. } = self.exports.into_parts().unwrap();
        PassageStart { doors, scene }
    }
}

struct Differences {
    messages: Vec<String>,
}

impl Differences {
    fn check(&mut self, field: &str, expected: &str, actual: &str) {
        if expected != actual {
            self.messages
                .push(format!("{field}: expected {expected}, got {actual}"));
        }
    }
}

fn check_after_keys(vector: &Vector) {
    let after = &vector.after;
    assert_eq!(
        after.unknown.0,
        BTreeSet::new(),
        "unknown after keys: {:?}",
        after.unknown.0
    );
    assert_eq!(
        after.completed_load.is_some(),
        vector.complete_load.is_some(),
        "completed_load answers complete_load"
    );
}

fn progress_differences(
    vector: &Vector,
    expected: &Doors,
    stepped: &Stepped,
    found: &mut Differences,
) {
    let after = &vector.after;
    check_after_keys(vector);
    let expected_progress = passage_of(expected);
    let actual = passage_of(stepped.exports.doors());
    if after.passage.contents.is_some() {
        found.check(
            "contents",
            &format!("{:?}", expected_progress.map(|passage| passage.contents)),
            &format!("{:?}", actual.map(|passage| passage.contents)),
        );
    }
    if after.passage.pending_music.is_some() {
        found.check(
            "pending_music",
            &format!(
                "{:?}",
                expected_progress.map(|passage| passage.pending_music.as_slice())
            ),
            &format!(
                "{:?}",
                actual.map(|passage| passage.pending_music.as_slice())
            ),
        );
    }
    if after.completed_load.is_some() {
        found.check(
            "completed_load",
            &format!("{:?}", after.completed_load),
            &format!("{:?}", stepped.completed_load),
        );
    }
}

fn check_colours(vector: &Vector, scene: &Scene, found: &mut Differences) {
    for (i, colour) in vector.colours.iter().enumerate() {
        let record = &colour.after;
        found.check(
            &format!("colour {i}"),
            &format!("{:04X} {:04X}", record.now.bits(), record.goal.bits()),
            &format!(
                "{:04X} {:04X}",
                scene
                    .palettes
                    .current
                    .0
                    .get(i)
                    .expect("a listed slot")
                    .bits(),
                scene
                    .palettes
                    .target
                    .0
                    .get(i)
                    .expect("a listed slot")
                    .bits()
            ),
        );
    }
}

fn check_report(after: &AfterRecord, report: &rooms::doors::Report, found: &mut Differences) {
    found.check(
        "runs",
        &format!("{:?}", runs(&after.runs)),
        &format!("{:?}", report.runs),
    );
    found.check(
        "load",
        &format!("{:?}", after.load.map(DoorwayId)),
        &format!("{:?}", report.load),
    );
    found.check(
        "lines_end",
        &format!(
            "{:?}",
            after.lines_end.unwrap_or(PassageLineEffects::Continue)
        ),
        &format!("{:?}", report.lines_end),
    );
    found.check(
        "music",
        &format!("{:?}", after.music),
        &format!("{:?}", report.music),
    );
    check_report_sounds(after, report, found);
}

fn check_report_sounds(
    after: &AfterRecord,
    report: &rooms::doors::Report,
    found: &mut Differences,
) {
    let expected_sound = SoundExpectations::of(&after.sounds);
    found.check(
        "sounds",
        &format!("{:?}", (expected_sound.offer, expected_sound.permission)),
        &format!("{:?}", (report.sound_offer, report.sound_permission)),
    );
    found.check(
        "her_sounds",
        &format!("{:?}", her_sound(&after.her_sounds)),
        &format!("{:?}", report.her_sound),
    );
    found.check(
        "finished",
        &format!("{:?}", finishing(after)),
        &format!("{:?}", report.finishing),
    );
    found.check(
        "minimap_on",
        &format!(
            "{:?}",
            after.minimap_on.unwrap_or(PassageMiniMap::Unchanged)
        ),
        &format!("{:?}", report.minimap_on),
    );
}

fn check_positions(after: &AfterRecord, scene: &Scene, found: &mut Differences) {
    for (name, expected, actual) in [
        ("her", after.her, scene.her),
        ("camera", after.camera, scene.camera),
    ] {
        found.check(
            name,
            &format!("{} {}", ps_text(expected.x), ps_text(expected.y)),
            &format!("{} {}", ps_text(actual.x), ps_text(actual.y)),
        );
    }
    found.check(
        "seen",
        &format!("{:?}", after.seen),
        &format!("{:?}", scene.seen),
    );
}

fn differences(vector: &Vector, doors_before: &Doors, stepped: &Stepped) -> Vec<String> {
    let after = &vector.after;
    let exports = &stepped.exports;
    let expected_doors = doors(&after.passage);
    let mut found = Differences {
        messages: Vec::new(),
    };
    progress_differences(vector, &expected_doors, stepped, &mut found);
    let scene = &exports.scene;
    let report = &exports.report;
    found.check(
        "phase",
        &format!("{:?}", record_of(&expected_doors)),
        &format!("{:?}", record_of(exports.doors())),
    );
    check_positions(after, scene, &mut found);
    check_colours(vector, scene, &mut found);
    check_report(after, report, &mut found);
    let passing = match doors_before {
        Doors::Play => rooms::doors::DoorActivity::Play,
        Doors::Passing(_) => rooms::doors::DoorActivity::Passing,
    };
    found.check(
        "passing",
        &format!("{passing:?}"),
        &format!("{:?}", report.passing),
    );
    found.messages
}

fn vector_file() -> VectorFile {
    vector_file::load("world-doors").expect("the vector file reads")
}

fn vectors() -> vector_file::NonEmpty<Vector> {
    vector_file().vector
}

#[test]
fn countdown_publication_takes_precedence_over_other_sprites() {
    use hud::PassageDraws;
    use types::set_of;

    struct DrawCase {
        runs: Set<Activity>,
        draws: PassageDraws,
    }

    for DrawCase { runs, draws } in [
        DrawCase {
            runs: set_of([]),
            draws: PassageDraws::Nothing,
        },
        DrawCase {
            runs: set_of([Activity::Drawn]),
            draws: PassageDraws::OtherSprites,
        },
        DrawCase {
            runs: set_of([Activity::Timer]),
            draws: PassageDraws::Countdown,
        },
        DrawCase {
            runs: set_of([Activity::Timer, Activity::Drawn]),
            draws: PassageDraws::Countdown,
        },
    ] {
        let report = rooms::doors::Report {
            runs,
            ..rooms::doors::Report::play()
        };
        assert_eq!(play::passage_draws(&report), draws);
    }
}

#[test]
fn every_vector_passes() {
    let vectors = vectors();
    let predecessors: BTreeSet<&str> = vectors
        .iter()
        .filter_map(|vector| vector.continues.as_deref())
        .collect();
    let mut run = VectorRun {
        ids: BTreeSet::new(),
        carried: BTreeMap::new(),
    };
    let _ = vector_file::check_cases(vectors.iter().map(|vector| run.case(vector, &predecessors)))
        .expect("every vector case passes");
}

struct VectorRun {
    ids: BTreeSet<String>,
    carried: BTreeMap<String, PassageStart>,
}

impl VectorRun {
    fn case(&mut self, vector: &Vector, predecessors: &BTreeSet<&str>) -> Result<(), String> {
        assert_eq!(
            self.ids.replace(vector.id.clone()),
            None,
            "a repeated id: {}",
            vector.id
        );
        let start = continued_start(vector, &mut self.carried);
        let doors_before = start.doors.clone();
        let stepped = vector.step(start);
        let result =
            vector_file::case_result(&vector.id, &differences(vector, &doors_before, &stepped));
        if predecessors.contains(vector.id.as_str()) {
            let _ = self.carried.insert(vector.id.clone(), stepped.carried());
        }
        result
    }
}

fn continued_start(vector: &Vector, carried: &mut BTreeMap<String, PassageStart>) -> PassageStart {
    let start = vector.start();
    let Some(previous) = &vector.continues else {
        return start;
    };
    let removed = carried.remove(previous);
    assert_ne!(removed, None, "{}: {previous} has not run", vector.id);
    let carried_start = removed.expect("the previous vector has run");
    assert_eq!(
        carried_start, start,
        "{}: before continues {previous}",
        vector.id
    );
    PassageStart {
        doors: checkpointed(&carried_start.doors),
        ..carried_start
    }
}

fn named_vector(id: &str) -> Vector {
    let found = vectors().into_iter().find(|vector| vector.id == id);
    assert_ne!(
        found.as_ref().map(|vector| &vector.id),
        None,
        "missing vector {id}"
    );
    found.expect("the vector is in the file")
}

#[test]
fn interrupted_darkening_carries_phase_and_colours_to_publication() {
    let cuts = [
        "dark-interrupted-pending",
        "dark-interrupted-ready",
        "dark-interrupted-publish",
    ]
    .map(named_vector);
    let [first, ..] = &cuts;
    let _ = cuts.iter().fold(first.start(), step_interrupted);
}

fn step_interrupted(start: PassageStart, cut: &Vector) -> PassageStart {
    assert_eq!(start, cut.start(), "{}: carried state at start", cut.id);
    let doors_before = start.doors.clone();
    let stepped = cut.step(start);
    let failures = differences(cut, &doors_before, &stepped);
    assert_eq!(failures, [""; 0], "{}: {failures:?}", cut.id);
    stepped.carried()
}

struct Signals {
    turn_ready: PassageWork,
    publishes: PassagePublication,
}

struct SignalCase {
    vector: &'static str,
    signals: [Signals; 2],
}

const READY: Signals = Signals {
    turn_ready: PassageWork::Ready,
    publishes: PassagePublication::Held,
};
const HELD: Signals = Signals {
    turn_ready: PassageWork::Pending,
    publishes: PassagePublication::Held,
};
const PUBLISHED: Signals = Signals {
    turn_ready: PassageWork::Pending,
    publishes: PassagePublication::Publishes,
};
const PASSAGE_SIGNAL_CASES: &[SignalCase] = &[
    SignalCase {
        vector: "slide-left",
        signals: [READY, PUBLISHED],
    },
    SignalCase {
        vector: "loading-done",
        signals: [READY, PUBLISHED],
    },
    SignalCase {
        vector: "forced-wait",
        signals: [HELD, PUBLISHED],
    },
];

#[test]
fn independent_signals_preserve_the_slide_wait_and_restarts() {
    for case in PASSAGE_SIGNAL_CASES {
        let id = case.vector;
        let vector = named_vector(id);
        let PassageStart { doors, scene } = vector.start();
        let expected = vector
            .step(PassageStart {
                doors: doors.clone(),
                scene: scene.clone(),
            })
            .exports;
        let play = vector.play();
        let base = play.inputs(&vector.inputs, vector.groups());
        for &Signals {
            turn_ready,
            publishes,
        } in &case.signals
        {
            let input = Inputs {
                turn_ready,
                publishes,
                ..base
            };
            let result = doors
                .clone()
                .step(scene.clone(), &input, &rules(vector.rules.as_ref()));
            assert_eq!(
                result, expected,
                "{id}: ready={turn_ready:?}, publishes={publishes:?}"
            );
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ContentsStep {
    id: String,
    work_frame: Option<u8>,
    before: ContentsProgress,
    restore: Continuation,
    observed: ContentsProgress,
    ready: rooms::doors::PassageWork,
    after: ContentsProgress,
    offers: Vec<ContentsOpportunity>,
    set_music: ExpectedSetMusic,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum CountRestart {
    Continues,
    Restarts,
}

#[derive(Deserialize, PartialEq, Eq)]
enum Continuation {
    Live,
    Restore,
}

#[derive(Deserialize, PartialEq, Eq)]
enum ExpectedSetMusic {
    Quiet,
    Asked,
}

const CONTENTS_ROOM_SET: &str = "Ridley";
const CONTENTS_WORK_FRAME: u8 = 1;
const CONTENTS_WORK_SLIDE: u16 = 10;

fn is_held_as(doors: &Doors, fresh: &Passage) -> bool {
    matches!(passage_of(doors), Some(held) if held.phase == fresh.phase && held.contents == fresh.contents)
}

fn arriving(n: u8, contents: ContentsProgress) -> Passage {
    Passage {
        phase: Phase::Arriving {
            placed: rooms::doors::ArrivalPlacement::Placed,
            n: WorkFrames::new(n).expect("n is 0 to 2"),
        },
        door: UNNAMED_DOOR,
        arrival: Some(Arrival {
            way: Heading::Right,
            view: Pair {
                x: Wrapping(0x0100),
                y: Wrapping(0),
            },
            speed: None,
            spawn: None,
            escape_route: rooms::doors::EscapeRoute::Elsewhere,
        }),
        slide_frames: CONTENTS_WORK_SLIDE,
        contents,
        pending_music: Vec::new(),
        pending_draws: 0,
    }
}

impl ContentsStep {
    fn work_frame(&self) -> u8 {
        self.work_frame.unwrap_or(CONTENTS_WORK_FRAME)
    }

    fn start(&self, previous: Option<Doors>) -> Doors {
        let fresh = arriving(self.work_frame(), self.before);
        let doors = match previous.filter(|doors| is_held_as(doors, &fresh)) {
            Some(carried) => carried,
            None => Doors::Passing(fresh),
        };
        if self.restore == Continuation::Restore {
            checkpointed(&doors)
        } else {
            doors
        }
    }

    fn inputs_record(&self) -> InputsRecord {
        InputsRecord {
            turn_ready: Some(self.ready),
            publishes: Some(match self.ready {
                PassageWork::Ready => PassagePublication::Publishes,
                PassageWork::Pending => PassagePublication::Held,
            }),
            room_music: Some(RoomMusicRecord {
                set: Some(MusicSet::new(Cow::Borrowed(CONTENTS_ROOM_SET))),
                track: None,
            }),
            ..InputsRecord::default()
        }
    }
}

fn checkpointed(doors: &Doors) -> Doors {
    let saved = toml::to_string(doors).expect("a saved passage");
    toml::from_str(&saved).expect("a restored passage")
}

fn contents_scene() -> Scene {
    Scene {
        her: Pair {
            x: Wrapping(0x00F0_C800),
            y: Wrapping(0x0094_FFFF),
        },
        seen: Pair {
            x: Wrapping(0x00F0),
            y: Wrapping(0x0094),
        },
        camera: Pair {
            x: Wrapping(0x0004_D900),
            y: Wrapping(0x0000_A400),
        },
        palettes: palettes(&[]),
    }
}

const fn held_contents(doors: &Doors) -> Option<ContentsProgress> {
    match doors {
        Doors::Passing(passage) => Some(passage.contents),
        Doors::Play => None,
    }
}

fn contents_differences(step: &ContentsStep, exports: &Exports) -> Vec<String> {
    let mut found = Vec::new();
    if exports.report.contents != step.offers {
        found.push(format!(
            "offers: expected {:?}, got {:?}",
            step.offers, exports.report.contents
        ));
    }
    if exports.report.population_draws != 0 {
        found.push(format!(
            "population draws: expected 0, got {}",
            exports.report.population_draws
        ));
    }
    let held = held_contents(exports.doors());
    if held != Some(step.after) {
        found.push(format!("held: expected {:?}, got {held:?}", step.after));
    }
    let declared_requests = if step.set_music == ExpectedSetMusic::Asked {
        Some([
            MusicRequest::stop(),
            MusicRequest::usual(MusicChange::Set(MusicSet::new(Cow::Borrowed(
                CONTENTS_ROOM_SET,
            )))),
        ])
    } else {
        None
    };
    let set_requests = declared_requests.as_slice().as_flattened();
    if exports.report.music != set_requests {
        found.push(format!(
            "music: expected {set_requests:?}, got {:?}",
            exports.report.music
        ));
    }
    found
}

#[test]
fn every_contents_step_offers_each_opportunity_once() {
    let steps = vector_file().contents_step;
    let mut previous = None;
    let _ = vector_file::check_cases(steps.iter().map(|step| contents_case(step, &mut previous)))
        .expect("every vector case passes");
}

fn contents_case(step: &ContentsStep, previous: &mut Option<Doors>) -> Result<(), String> {
    let doors = step.start(previous.take());
    assert_eq!(
        held_contents(&doors),
        Some(step.before),
        "{}: start",
        step.id
    );
    let record = step.inputs_record();
    let play = PlayRecords::of(&record);
    let input = Inputs {
        contents: step.observed,
        ..play.inputs(&record, std::array::repeat(ColourGroup::Other))
    };
    let exports = doors.step(contents_scene(), &input, &Rules::default());
    let result = vector_file::case_result(&step.id, &contents_differences(step, &exports));
    let _ = previous.replace(exports.into_parts().unwrap().doors);
    result
}

#[test]
fn a_saved_passage_requires_its_contents_progress_music_and_draws() {
    let passage = Passage {
        pending_draws: 3,
        pending_music: Vec::new(),
        ..arriving(CONTENTS_WORK_FRAME, ContentsProgress::Population)
    };
    let saved = toml::to_string(&passage).unwrap();
    assert_eq!(toml::from_str::<Passage>(&saved).unwrap(), passage);

    for field in ["contents", "pending_music", "pending_draws"] {
        let key = format!("{field} = ");
        let incomplete = saved
            .lines()
            .filter(|line| !line.starts_with(&key))
            .collect::<Vec<&str>>()
            .join("\n");
        assert_ne!(incomplete.trim(), saved.trim(), "{field}");
        let error = toml::from_str::<Passage>(&incomplete).unwrap_err();
        assert_ne!(
            error.message().find(&format!("missing field `{field}`")),
            None
        );
    }
}

#[test]
fn each_colour_requires_a_bounded_goal_and_an_observed_result() {
    let valid = r#"now = 0x7FFF
goal = 0
group = "Other"
after = { now = 0, goal = 0 }"#;
    let observed = toml::from_str::<ColourRecord>(valid).unwrap();
    assert_eq!(observed.now.bits(), 32767);
    assert_eq!(observed.goal.bits(), 0);
    assert_eq!(observed.group, GroupName::Other);
    assert_eq!(observed.after.now.bits(), 0);
    assert_eq!(observed.after.goal.bits(), 0);

    let admitted_now = |text: &str| {
        toml::from_str::<ColourRecord>(text)
            .ok()
            .map(|row| row.now.bits())
    };
    assert_eq!(admitted_now(&valid.replace("0x7FFF", "0x8000")), None);
    assert_eq!(admitted_now(&valid.replace("0x7FFF", r#""7FFF""#)), None);
    assert_eq!(admitted_now(valid.split_once("after").unwrap().0), None);
    assert_eq!(
        toml::from_str::<ColourRecord>(&valid.replacen("\ngoal = 0\n", "\ngoal = 32768\n", 1))
            .ok()
            .map(|row| row.goal.bits()),
        None
    );
}

#[test]
fn an_after_key_no_field_takes_is_kept_for_rejection() {
    let after: AfterRecord = toml::from_str(
        r#"
phase = "Play"
her = { x = 0, y = 0 }
seen = { x = 0, y = 0 }
camera = { x = 0, y = 0 }
runs = []
sounds = []
her_sounds = []
finished = "Publishes"
restart = "Continues"
stray = { nested = [1, 2] }
"#,
    )
    .expect("an after record");
    assert_eq!(after.unknown.0, BTreeSet::from(["stray".to_owned()]));
    assert_eq!(after.passage.phase, PhaseName::Play);
}

struct UnknownKeys(BTreeSet<String>);

struct UnknownKeysVisitor;

impl<'de> Visitor<'de> for UnknownKeysVisitor {
    type Value = UnknownKeys;

    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("the after keys no field takes")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut keys = BTreeSet::new();
        while let Some(key) = map.next_key::<String>()? {
            let _ = map.next_value::<IgnoredAny>()?;
            let _ = keys.insert(key);
        }
        Ok(UnknownKeys(keys))
    }
}

impl<'de> Deserialize<'de> for UnknownKeys {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(UnknownKeysVisitor)
    }
}

#[derive(PartialEq)]
struct PendingLoadSnapshot {
    contents: ContentsProgress,
    pending_music: Vec<MusicRequest>,
}

impl std::fmt::Debug for PendingLoadSnapshot {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_tuple("")
            .field(&self.contents)
            .field(&self.pending_music)
            .finish()
    }
}

fn pending_snapshot(exports: &Exports) -> Option<PendingLoadSnapshot> {
    passage_of(exports.doors()).map(|passage| PendingLoadSnapshot {
        contents: passage.contents,
        pending_music: passage.pending_music.clone(),
    })
}

fn fight_placement_music() -> [MusicRequest; 2] {
    [
        MusicRequest::stop(),
        MusicRequest {
            change: MusicChange::Track(MusicTrack::new(Cow::Borrowed("Fight"))),
            delay: MusicPasses::MINIMUM,
            admission: MusicAdmission::KeepAtSeven,
        },
    ]
}

const LAIR_SET_REQUEST: MusicRequest =
    MusicRequest::usual(MusicChange::Set(MusicSet::new(Cow::Borrowed("Lair"))));

fn asked_load_step() -> Exports {
    let vector = named_vector("building-placement-music");
    let exports = vector.step_alone(vector.start());
    assert_eq!(
        exports.report.load,
        Some(DoorwayId(5)),
        "the step asks for the room"
    );
    exports
}

#[test]
fn the_step_that_asked_takes_its_load_once() {
    let mut exports = asked_load_step();
    let first = fight_placement_music();
    assert_eq!(complete(&mut exports, &first), Ok(()));
    assert_eq!(
        complete(&mut exports, &[LAIR_SET_REQUEST]),
        Err(NotCompleted::NotAsked),
        "a second completion"
    );
    assert_eq!(
        pending_snapshot(&exports),
        Some(PendingLoadSnapshot {
            contents: ContentsProgress::BeforeSet,
            pending_music: first.to_vec(),
        }),
        "the first accepted requests survive"
    );
}

#[test]
fn a_load_added_to_the_report_authorizes_nothing() {
    let vector = named_vector("prepare");
    let mut exports = vector.step_alone(vector.start());
    assert_eq!(exports.report.load, None, "the step asks for no room");
    exports.report.load = Some(DoorwayId(5));
    let before = pending_snapshot(&exports);
    assert_eq!(
        complete(&mut exports, &[MusicRequest::stop()]),
        Err(NotCompleted::NotAsked)
    );
    assert_eq!(pending_snapshot(&exports), before, "nothing taken");
}

#[test]
fn a_missing_or_mismatched_reply_is_refused() {
    let mut failed_step = asked_load_step();
    failed_step.room_load().unwrap().failed();
    let expected = failed_step.into_parts().unwrap();
    check_missing_reply(&expected);
    check_other_doorway(&expected);
}

fn check_missing_reply(expected: &StepParts) {
    let mut exports = asked_load_step();
    let pending = exports.room_load().expect("the asked load");
    assert_eq!(pending.loaded(None), Err(CompletionRefusal::Missing));
    assert_eq!(
        exports.room_load().map(|load| load.doorway()),
        None,
        "spent"
    );
    assert_eq!(&exports.into_parts().unwrap(), expected);
}

fn check_other_doorway(expected: &StepParts) {
    let unchanged = PendingLoadSnapshot {
        contents: ContentsProgress::Population,
        pending_music: Vec::from([LAIR_SET_REQUEST]),
    };
    let mut asked = asked_load_step();
    let requested = asked.room_load().expect("the asked load");
    let other = RoomLoadCompletion {
        doorway: DoorwayId(6),
        placement_music: Vec::from([MusicRequest::stop()]),
        pending_draws: 0,
    };
    assert_eq!(
        requested.loaded(Some(other)),
        Err(CompletionRefusal::OtherDoorway {
            asked: DoorwayId(5),
            completed: DoorwayId(6),
        })
    );
    assert_eq!(
        pending_snapshot(&asked),
        Some(unchanged),
        "a refused reply leaves the passage's requests"
    );
    assert_eq!(
        &asked.into_parts().unwrap(),
        expected,
        "a refused reply leaves the doors, scene and report as they were"
    );
}

#[test]
fn an_unanswered_load_prevents_extracting_completed_parts() {
    let mut exports = asked_load_step();
    {
        let pending = exports.room_load().expect("the asked load");
        assert_eq!(pending.doorway(), DoorwayId(5));
    }
    assert_eq!(exports.room_load().map(|load| load.doorway()), None);
    assert_eq!(exports.into_parts().unwrap_err().doorway, DoorwayId(5));

    let unclaimed = asked_load_step();
    assert_eq!(unclaimed.into_parts().unwrap_err().doorway, DoorwayId(5));
}

#[test]
fn an_explicit_failed_load_leaves_the_staged_passage_unchanged() {
    let mut exports = asked_load_step();
    let staged = StepParts {
        doors: exports.doors().clone(),
        scene: exports.scene.clone(),
        report: exports.report.clone(),
    };

    exports.room_load().unwrap().failed();
    assert_eq!(exports.room_load().map(|load| load.doorway()), None);
    assert_eq!(exports.into_parts().unwrap(), staged);
}

#[test]
fn a_reply_updates_only_the_passage_that_asked() {
    let mut untouched = asked_load_step();
    let mut exports = asked_load_step();
    let requests = Vec::from(fight_placement_music());
    assert_eq!(complete(&mut exports, &requests), Ok(()));
    untouched.room_load().unwrap().failed();
    let unchanged = untouched.into_parts().unwrap();
    let StepParts {
        doors,
        scene,
        report,
    } = exports.into_parts().unwrap();
    assert_eq!(scene, unchanged.scene, "the scene");
    assert_eq!(report, unchanged.report, "the report");
    let asked = passage_of(&unchanged.doors).expect("the asking step is a passage");
    assert_eq!(
        doors,
        Doors::Passing(Passage {
            contents: ContentsProgress::BeforeSet,
            pending_music: requests,
            ..asked.clone()
        }),
        "only the asked passage's progress changes"
    );
}
