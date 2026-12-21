#![cfg(test)]

use core::num::Wrapping;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use render::{Colour, PALETTE_SLOTS, Palette, Palettes};
use rooms::doors::{
    Activity, Arrival, Axis, ColourGroup, ContentsOpportunity, ContentsProgress, Door, DoorCell,
    Doors, Exports, FadeTime, Finishing, FrameOfPlay, HerSound, Inputs, Leads, Passage,
    PassageLineEffects, PassageMiniMap, PassagePublication, PassageSoundPermission, PassageSounds,
    PassageTimer, PassageWork, Phase, RoomLoadCompletion, RoomLoadCompletionRefusal, RoomMusic,
    Rules, Scene, SlideScreen, WorkFrames,
};
use serde::de::{IgnoredAny, MapAccess, Visitor};
use serde::{Deserialize, Serialize};
use sound::{
    CueId, EffectOffer, MusicAdmission, MusicChange, MusicHeard, MusicPasses, MusicPlace,
    MusicReply, MusicRequest, MusicSet, MusicTrack, MusicTrackSelection, MusicWaiting,
};
use types::{Cell, DoorwayId, Fixed, Heading, Pair, Parts, Position, Px, Set, Touch, Way, fixed};

const UNNAMED_DOOR: Door = Door {
    doorway: DoorwayId(1),
    items_dark: rooms::doors::ItemVisibility::Visible,
};
const UNNAMED_DOOR_RECORD: DoorRecord = door_record(UNNAMED_DOOR);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    vector: Vec<Vector>,
    contents_step: Vec<ContentsStep>,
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
    her: [String; 2],
    seen: [String; 2],
    camera: [String; 2],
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
    t: Option<u16>,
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

const fn contents(name: ContentsName) -> ContentsProgress {
    match name {
        ContentsName::BeforeSet => ContentsProgress::BeforeSet,
        ContentsName::RoomSet => ContentsProgress::RoomSet,
        ContentsName::Population => ContentsProgress::Population,
    }
}

#[derive(Deserialize, Debug, PartialEq, Eq, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct DoorRecord {
    doorway: u16,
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

    fn contents(&self) -> ContentsProgress {
        self.contents.map(contents).unwrap_or_default()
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
    way: WayName,
    view: [String; 2],
    speed: Option<String>,
    spawn: Option<[String; 2]>,
}

#[derive(Deserialize, Debug, PartialEq, Eq, Clone, Copy)]
enum WayName {
    Down,
    Left,
    Right,
    Up,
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
    across: Option<String>,
    down_up: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ColourRecord {
    now: String,
    goal: String,
    group: GroupName,
}

#[derive(Deserialize, Clone, Copy)]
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
    set: Option<String>,
    track: Option<HeardRecord>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RoomMusicRecord {
    set: Option<String>,
    track: Option<HeardRecord>,
}

#[derive(Clone, Deserialize)]
#[serde(untagged)]
enum HeardRecord {
    Track(MusicTrackSelection),
    Silence(SilenceRecord),
}

#[derive(Clone, Deserialize)]
enum SilenceRecord {
    Silence,
}

impl From<HeardRecord> for MusicHeard {
    fn from(record: HeardRecord) -> Self {
        match record {
            HeardRecord::Track(track) => Self::Track(track),
            HeardRecord::Silence(SilenceRecord::Silence) => Self::Silence,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReachRecord {
    cell: [u16; 2],
    way: ReachWay,
    #[serde(rename = "through")]
    _through: Option<[u16; 2]>,
}

#[derive(Deserialize, Clone, Copy)]
enum ReachWay {
    Down,
    Left,
    Look,
    Right,
    Up,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DoorCellRecord {
    cell: [u16; 2],
    doorway: Option<u16>,
    items_dark: Option<rooms::doors::ItemVisibility>,
    nowhere: Option<NoExit>,
}

#[derive(Clone, Copy, Deserialize)]
enum NoExit {
    Nowhere,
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
    her: [String; 2],
    seen: [String; 2],
    camera: [String; 2],
    #[serde(default)]
    colours: Vec<GoalRecord>,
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GoalRecord {
    now: String,
    goal: String,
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

#[derive(Deserialize, Clone, Copy)]
enum HerSoundName {
    #[serde(rename = "at the door")]
    AtTheDoor,
    #[serde(rename = "spin again")]
    SpinAgain,
}

#[derive(Deserialize, Clone, Copy)]
enum ScreenName {
    FrontAndSprites,
    Sprites,
}

fn hex(text: &str) -> u16 {
    assert_eq!(text.len(), 4, "a hex part is 4 digits: {text}");
    let Ok(number) = u16::from_str_radix(text, 16) else {
        panic!("not hex: {text}")
    };
    number
}

fn ps(text: &str) -> Fixed {
    let Some((pixel, sub)) = text.split_once('.') else {
        panic!("not P.S: {text}")
    };
    fixed(Wrapping(hex(pixel)), hex(sub))
}

fn ps_text(value: Fixed) -> String {
    format!("{:04X}.{:04X}", value.pixel().0, value.sub())
}

fn position(texts: &[String; 2]) -> Position {
    Pair {
        x: ps(&texts[0]),
        y: ps(&texts[1]),
    }
}

fn pixels(texts: &[String; 2]) -> Pair<Px> {
    Pair {
        x: Wrapping(hex(&texts[0])),
        y: Wrapping(hex(&texts[1])),
    }
}

fn colour(text: &str) -> Colour {
    let Some(colour) = Colour::new(hex(text)) else {
        panic!("not a 15-bit colour: {text}")
    };
    colour
}

const fn way(name: WayName) -> Heading {
    match name {
        WayName::Down => Heading::Down,
        WayName::Left => Heading::Left,
        WayName::Right => Heading::Right,
        WayName::Up => Heading::Up,
    }
}

const fn way_name(way: Heading) -> WayName {
    match way {
        Heading::Down => WayName::Down,
        Heading::Left => WayName::Left,
        Heading::Right => WayName::Right,
        Heading::Up => WayName::Up,
    }
}

fn arrival(record: &ArrivalRecord) -> Arrival {
    Arrival {
        way: way(record.way),
        view: pixels(&record.view),
        speed: record.speed.as_deref().map(ps),
        spawn: record.spawn.as_ref().map(position),
        escape_route: rooms::doors::EscapeRoute::Elsewhere,
    }
}

fn arrival_record(arrival: Arrival) -> ArrivalRecord {
    ArrivalRecord {
        way: way_name(arrival.way),
        view: [
            format!("{:04X}", arrival.view.x.0),
            format!("{:04X}", arrival.view.y.0),
        ],
        speed: arrival.speed.map(ps_text),
        spawn: arrival.spawn.map(|Pair { x, y }| [ps_text(x), ps_text(y)]),
    }
}

fn needed<T>(field: Option<T>, phase: PhaseName, name: &str) -> T {
    let Some(value) = field else {
        panic!("{phase:?} needs {name}")
    };
    value
}

fn phase(record: &PassageRecord) -> Option<Phase> {
    let t = || FadeTime(needed(record.t, record.phase, "t"));
    let n = || needed(record.n, record.phase, "n");
    Some(match record.phase {
        PhaseName::Play => return None,
        PhaseName::Arriving => Phase::Arriving {
            placed: needed(record.placed, record.phase, "placed"),
            n: WorkFrames::new(n()).expect("n is 0 to 2"),
        },
        PhaseName::BeforeTheSlide => {
            Phase::BeforeTheSlide(WorkFrames::new(n()).expect("n is 0 to 2"))
        }
        PhaseName::Brightening => Phase::Brightening(t()),
        PhaseName::Darkening => Phase::Darkening(t()),
        PhaseName::Landing => Phase::Landing(WorkFrames::new(n()).expect("n is 0 to 1")),
        PhaseName::Music => Phase::Music {
            started: needed(record.started, record.phase, "started"),
        },
        PhaseName::Quieting => Phase::Quieting {
            asked: needed(record.asked, record.phase, "asked"),
        },
        PhaseName::Squaring => Phase::Squaring,
    })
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
        contents: record.contents(),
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
        assert!(
            record.contents.is_none() && record.pending_music.is_none(),
            "play holds no passage progress"
        );
    }
    doors
}

fn progress_of(doors: &Doors) -> Option<(ContentsProgress, &[MusicRequest])> {
    match doors {
        Doors::Passing(passage) => Some((passage.contents, &passage.pending_music)),
        Doors::Play => None,
    }
}

const fn door(record: DoorRecord) -> Door {
    Door {
        doorway: DoorwayId(record.doorway),
        items_dark: record.items_dark,
    }
}

const fn door_record(door: Door) -> DoorRecord {
    DoorRecord {
        doorway: door.doorway.0,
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
            t: Some(t.0),
            ..PassageRecord::named(PhaseName::Brightening)
        },
        Phase::Darkening(t) => PassageRecord {
            t: Some(t.0),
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
    let mut rules = Rules::default();
    let Some(record) = record else {
        return rules;
    };
    if let Some(steps) = record.steps {
        rules.fade_steps = steps;
    }
    let slide = record.slide.as_ref();
    if let Some(step) = slide.and_then(|slide| slide.step) {
        rules.slide_step = Wrapping(step);
    }
    if let Some(across) = slide.and_then(|slide| slide.across) {
        rules.slide_length[Axis::Across] = across;
    }
    if let Some(down_up) = slide.and_then(|slide| slide.down_up) {
        rules.slide_length[Axis::DownUp] = down_up;
    }
    let speeds = record.speeds.as_ref();
    if let Some(across) = speeds.and_then(|speeds| speeds.across.as_deref()) {
        rules.carry_speed[Axis::Across] = ps(across);
    }
    if let Some(down_up) = speeds.and_then(|speeds| speeds.down_up.as_deref()) {
        rules.carry_speed[Axis::DownUp] = ps(down_up);
    }
    rules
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
    assert!(
        colours.len() <= PALETTE_SLOTS,
        "more colours than the screen has"
    );
    let mut palettes = Palettes {
        current: Palette([Colour::BLACK; PALETTE_SLOTS]),
        target: Palette([Colour::BLACK; PALETTE_SLOTS]),
    };
    for (i, record) in colours.iter().enumerate() {
        palettes.current.0[i] = colour(&record.now);
        palettes.target.0[i] = colour(&record.goal);
    }
    palettes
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
                    way: match reach.way {
                        ReachWay::Down => Way::Move(Heading::Down),
                        ReachWay::Left => Way::Move(Heading::Left),
                        ReachWay::Look => Way::Look,
                        ReachWay::Right => Way::Move(Heading::Right),
                        ReachWay::Up => Way::Move(Heading::Up),
                    },
                })
                .collect(),
            door_cells: record
                .doors
                .iter()
                .map(|door| DoorCell {
                    cell: cell(door.cell),
                    leads: match (door.doorway, door.nowhere) {
                        (Some(doorway), None) => Leads::Doorway {
                            doorway: DoorwayId(doorway),
                            items_dark: door
                                .items_dark
                                .unwrap_or(rooms::doors::ItemVisibility::Visible),
                        },
                        (None, Some(NoExit::Nowhere)) if door.items_dark.is_none() => {
                            Leads::Nowhere
                        }
                        _ => panic!("a door cell leads to a doorway or nowhere"),
                    },
                })
                .collect(),
            music_reply: music_reply(record.music.as_ref()),
            room_music: room_music(record.room_music.as_ref()),
        }
    }
}

const NONE: &str = "None";
const CURRENT_SET: &str = "Station";

fn set_named(name: &str) -> Option<MusicSet> {
    Some(name)
        .filter(|&name| name != NONE)
        .map(|name| MusicSet::new(Cow::Owned(name.to_owned())))
}

fn music_reply(record: Option<&MusicReplyRecord>) -> MusicReply {
    let waiting = record.and_then(|record| record.waiting);
    let set = record.and_then(|record| record.set.as_deref());
    let track = record
        .and_then(|record| record.track.clone())
        .unwrap_or(HeardRecord::Track(MusicTrackSelection::Place(
            MusicPlace::new(2).unwrap(),
        )));
    MusicReply {
        waiting: waiting.unwrap_or(MusicWaiting::Ready),
        set: set_named(set.unwrap_or(CURRENT_SET)),
        track: MusicHeard::from(track),
    }
}

fn room_music(record: Option<&RoomMusicRecord>) -> RoomMusic {
    let set = record.and_then(|record| record.set.as_deref());
    let track = record.and_then(|record| record.track.clone());
    RoomMusic {
        set: set_named(set.unwrap_or(NONE)),
        track: track.map(MusicHeard::from),
    }
}

fn inputs<'a>(
    record: &InputsRecord,
    play: &'a PlayRecords,
    groups: [ColourGroup; PALETTE_SLOTS],
) -> Inputs<'a> {
    Inputs {
        play: FrameOfPlay {
            reached: &play.reached,
            door_cells: &play.door_cells,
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
        music_reply: &play.music_reply,
        room_music: &play.room_music,
        contents: record.contents.map(contents).unwrap_or_default(),
        escape: rooms::doors::EscapeContext::NoEscape,
    }
}

fn runs(names: &[RunName]) -> Set<Activity> {
    let mut set = Set::default();
    for &name in names {
        set.insert(match name {
            RunName::Blocks => Activity::Blocks,
            RunName::Drawn => Activity::Drawn,
            RunName::Enemies => Activity::Enemies,
            RunName::Projectiles => Activity::Projectiles,
            RunName::Tiles => Activity::Tiles,
            RunName::Timer => Activity::Timer,
        });
    }
    set
}

fn sounds(names: &[SoundName]) -> (Option<EffectOffer>, Option<PassageSoundPermission>) {
    let mut offer = None;
    let mut permission = None;
    for &name in names {
        match name {
            SoundName::Held => permission = Some(PassageSoundPermission::Hold),
            SoundName::LetThrough => permission = Some(PassageSoundPermission::Release),
            SoundName::Silence => offer = Some(EffectOffer::usual(CueId::BackgroundSilence)),
        }
    }
    (offer, permission)
}

fn her_sound(names: &[HerSoundName]) -> Option<HerSound> {
    assert!(
        names.len() <= 1,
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
        ScreenName::FrontAndSprites => SlideScreen::FrontAndSprites,
        ScreenName::Sprites => SlideScreen::Sprites,
    });
    match (after.finished, after.restart, screen) {
        (Held, CountRestart::Continues, None) => Finishing::Overrun,
        (Publishes, CountRestart::Continues, None) => Finishing::Finished,
        (Publishes, CountRestart::Restarts, Some(screen)) => Finishing::Restarts(screen),
        other => panic!("finished, restart and screen don't agree: {other:?}"),
    }
}

impl Vector {
    fn start(&self) -> (Doors, Scene) {
        (
            doors(&self.before),
            Scene {
                her: position(&self.her),
                seen: pixels(&self.seen),
                camera: position(&self.camera),
                palettes: palettes(&self.colours),
            },
        )
    }

    fn play(&self) -> PlayRecords {
        PlayRecords::of(&self.inputs)
    }

    fn frame_inputs<'a>(&self, play: &'a PlayRecords) -> Inputs<'a> {
        let mut groups = [ColourGroup::Other; PALETTE_SLOTS];
        for (entry, record) in groups.iter_mut().zip(&self.colours) {
            *entry = group(record.group);
        }
        inputs(&self.inputs, play, groups)
    }

    fn step_alone(&self, (doors, scene): (Doors, Scene)) -> Exports {
        let play = self.play();
        doors.step(
            scene,
            &self.frame_inputs(&play),
            &rules(self.rules.as_ref()),
        )
    }

    fn step(&self, start: (Doors, Scene)) -> Stepped {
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
    Refused(RoomLoadCompletionRefusal),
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
    fn carried(self) -> (Doors, Scene) {
        let (doors, scene, _) = self.exports.into_parts();
        (doors, scene)
    }
}

fn progress_differences(vector: &Vector, expected: &Doors, stepped: &Stepped) -> Vec<String> {
    let after = &vector.after;
    assert!(
        after.unknown.0.is_empty(),
        "unknown after keys: {:?}",
        after.unknown.0
    );
    assert_eq!(
        after.completed_load.is_some(),
        vector.complete_load.is_some(),
        "completed_load answers complete_load"
    );
    let mut found = Vec::new();
    let (expected, actual) = (progress_of(expected), progress_of(stepped.exports.doors()));
    let mut check = |field: &str, expected: String, actual: String| {
        if expected != actual {
            found.push(format!("{field}: expected {expected}, got {actual}"));
        }
    };
    if after.passage.contents.is_some() {
        check(
            "contents",
            format!("{:?}", expected.map(|(held, _)| held)),
            format!("{:?}", actual.map(|(held, _)| held)),
        );
    }
    if after.passage.pending_music.is_some() {
        check(
            "pending_music",
            format!("{:?}", expected.map(|(_, pending)| pending)),
            format!("{:?}", actual.map(|(_, pending)| pending)),
        );
    }
    if after.completed_load.is_some() {
        check(
            "completed_load",
            format!("{:?}", after.completed_load),
            format!("{:?}", stepped.completed_load),
        );
    }
    found
}

fn check_colours(vector: &Vector, scene: &Scene, check: &mut impl FnMut(&str, String, String)) {
    let after = &vector.after;
    assert_eq!(
        after.colours.len(),
        vector.colours.len(),
        "after gives each colour before gives"
    );
    for (i, record) in after.colours.iter().enumerate() {
        check(
            &format!("colour {i}"),
            format!(
                "{:04X} {:04X}",
                colour(&record.now).bits(),
                colour(&record.goal).bits()
            ),
            format!(
                "{:04X} {:04X}",
                scene.palettes.current.0[i].bits(),
                scene.palettes.target.0[i].bits()
            ),
        );
    }
}

fn differences(vector: &Vector, doors_before: &Doors, stepped: &Stepped) -> Vec<String> {
    let after = &vector.after;
    let exports = &stepped.exports;
    let expected_doors = doors(&after.passage);
    let mut found = progress_differences(vector, &expected_doors, stepped);
    let mut check = |field: &str, expected: String, actual: String| {
        if expected != actual {
            found.push(format!("{field}: expected {expected}, got {actual}"));
        }
    };
    let scene = &exports.scene;
    let report = &exports.report;
    check(
        "phase",
        format!("{:?}", record_of(&expected_doors)),
        format!("{:?}", record_of(exports.doors())),
    );
    for (name, expected, actual) in [
        ("her", position(&after.her), scene.her),
        ("camera", position(&after.camera), scene.camera),
    ] {
        check(
            name,
            format!("{} {}", ps_text(expected.x), ps_text(expected.y)),
            format!("{} {}", ps_text(actual.x), ps_text(actual.y)),
        );
    }
    check(
        "seen",
        format!("{:?}", pixels(&after.seen)),
        format!("{:?}", scene.seen),
    );
    check_colours(vector, scene, &mut check);
    check(
        "runs",
        format!("{:?}", runs(&after.runs)),
        format!("{:?}", report.runs),
    );
    check(
        "load",
        format!("{:?}", after.load.map(DoorwayId)),
        format!("{:?}", report.load),
    );
    check(
        "lines_end",
        format!(
            "{:?}",
            after.lines_end.unwrap_or(PassageLineEffects::Continue)
        ),
        format!("{:?}", report.lines_end),
    );
    check(
        "music",
        format!("{:?}", after.music),
        format!("{:?}", report.music),
    );
    check(
        "sounds",
        format!("{:?}", sounds(&after.sounds)),
        format!("{:?}", (report.sound_offer, report.sound_permission)),
    );
    check(
        "her_sounds",
        format!("{:?}", her_sound(&after.her_sounds)),
        format!("{:?}", report.her_sound),
    );
    check(
        "finished",
        format!("{:?}", finishing(after)),
        format!("{:?}", report.finishing),
    );
    check(
        "minimap_on",
        format!(
            "{:?}",
            after.minimap_on.unwrap_or(PassageMiniMap::Unchanged)
        ),
        format!("{:?}", report.minimap_on),
    );
    let passing = report.passing == rooms::doors::DoorActivity::Passing;
    check(
        "passing",
        (!matches!(doors_before, Doors::Play)).to_string(),
        passing.to_string(),
    );
    found
}

fn vector_file() -> VectorFile {
    vector_file::load("world-doors").expect("the vector file reads")
}

fn vectors() -> Vec<Vector> {
    vector_file().vector
}

#[test]
fn countdown_publication_takes_precedence_over_other_sprites() {
    use hud::PassageDraws;
    use types::set_of;

    let mut report = rooms::doors::Report::play();
    for (runs, draws) in [
        (set_of([]), PassageDraws::Nothing),
        (set_of([Activity::Drawn]), PassageDraws::OtherSprites),
        (set_of([Activity::Timer]), PassageDraws::Countdown),
        (
            set_of([Activity::Timer, Activity::Drawn]),
            PassageDraws::Countdown,
        ),
    ] {
        report.runs = runs;
        assert_eq!(play::passage_draws(&report), draws);
    }
}

#[test]
fn every_vector_passes() {
    let mut ids = BTreeSet::new();
    let mut carried = BTreeMap::new();
    vector_file::check_cases(vectors().iter().map(|vector| {
        assert!(
            ids.insert(vector.id.clone()),
            "a repeated id: {}",
            vector.id
        );
        let start = continued_start(vector, &mut carried);
        let doors_before = start.0.clone();
        let stepped = vector.step(start);
        let result =
            vector_file::case_result(&vector.id, &differences(vector, &doors_before, &stepped));
        carried.insert(vector.id.clone(), stepped.carried());
        result
    }));
}

fn continued_start(
    vector: &Vector,
    carried: &mut BTreeMap<String, (Doors, Scene)>,
) -> (Doors, Scene) {
    let start = vector.start();
    let Some(previous) = &vector.continues else {
        return start;
    };
    let Some((doors, scene)) = carried.remove(previous) else {
        panic!("{}: {previous} has not run", vector.id)
    };
    assert_eq!(
        (&doors, &scene),
        (&start.0, &start.1),
        "{}: before continues {previous}",
        vector.id
    );
    (checkpointed(&doors), scene)
}

fn named_vector<'a>(vectors: &'a [Vector], id: &str) -> &'a Vector {
    let Some(vector) = vectors.iter().find(|vector| vector.id == id) else {
        panic!("missing vector {id}")
    };
    vector
}

#[test]
fn interrupted_darkening_carries_phase_and_colours_to_publication() {
    let vectors = vectors();
    let cuts = [
        "dark-interrupted-pending",
        "dark-interrupted-ready",
        "dark-interrupted-publish",
    ]
    .map(|id| named_vector(&vectors, id));
    let mut start = cuts[0].start();
    for cut in cuts {
        assert_eq!(start, cut.start(), "{}: carried state at start", cut.id);
        let doors_before = start.0.clone();
        let stepped = cut.step(start);
        let failures = differences(cut, &doors_before, &stepped);
        assert!(failures.is_empty(), "{}: {failures:?}", cut.id);
        start = stepped.carried();
    }
}

#[test]
fn independent_signals_preserve_the_slide_wait_and_restarts() {
    let vectors = vectors();
    let ready = (PassageWork::Ready, PassagePublication::Held);
    let held = (PassageWork::Pending, PassagePublication::Held);
    let published = (PassageWork::Pending, PassagePublication::Publishes);
    for (id, signals) in [
        ("slide-left", [ready, published]),
        ("loading-done", [ready, published]),
        ("forced-wait", [held, published]),
    ] {
        let vector = named_vector(&vectors, id);
        let (doors, scene) = vector.start();
        let expected = vector.step((doors.clone(), scene.clone())).exports;
        let play = vector.play();
        let mut input = vector.frame_inputs(&play);
        for (ready, publishes) in signals {
            input.turn_ready = ready;
            input.publishes = publishes;
            let result = doors
                .clone()
                .step(scene.clone(), &input, &rules(vector.rules.as_ref()));
            assert_eq!(
                result, expected,
                "{id}: ready={ready:?}, publishes={publishes:?}"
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
    #[serde(default)]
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

#[derive(Deserialize, Default, PartialEq, Eq)]
enum Continuation {
    #[default]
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
        let carried = previous.filter(|doors| match doors {
            Doors::Passing(passage) => {
                (passage.phase, passage.contents) == (fresh.phase, fresh.contents)
            }
            Doors::Play => false,
        });
        let doors = carried.unwrap_or(Doors::Passing(fresh));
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
                set: Some(CONTENTS_ROOM_SET.to_owned()),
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
        her: position(&["00F0.C800".to_owned(), "0094.FFFF".to_owned()]),
        seen: pixels(&["00F0".to_owned(), "0094".to_owned()]),
        camera: position(&["0004.D900".to_owned(), "0000.A400".to_owned()]),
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
    if exports.report.contents != step.offers.as_slice() {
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
    let set_requests = if step.set_music == ExpectedSetMusic::Asked {
        vec![
            MusicRequest::stop(),
            MusicRequest::usual(MusicChange::Set(MusicSet::new(Cow::Borrowed(
                CONTENTS_ROOM_SET,
            )))),
        ]
    } else {
        Vec::new()
    };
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
    vector_file::check_cases(steps.iter().map(|step| {
        let doors = step.start(previous.take());
        assert_eq!(
            held_contents(&doors),
            Some(step.before),
            "{}: start",
            step.id
        );
        let record = step.inputs_record();
        let play = PlayRecords::of(&record);
        let mut input = inputs(&record, &play, [ColourGroup::Other; PALETTE_SLOTS]);
        input.contents = step.observed;
        let exports = doors.step(contents_scene(), &input, &Rules::default());
        let result = vector_file::case_result(&step.id, &contents_differences(step, &exports));
        previous = Some(exports.into_parts().0);
        result
    }));
}

#[test]
fn a_passage_saved_without_contents_progress_starts_before_the_set() {
    let passage = arriving(CONTENTS_WORK_FRAME, ContentsProgress::Population);
    let older = SavedBeforeContents::Passing(PassageBeforeContents {
        phase: passage.phase,
        door: passage.door,
        arrival: passage.arrival,
        slide_frames: passage.slide_frames,
    });
    let saved = toml::to_string(&older).expect("an older saved passage");
    let restored: Doors = toml::from_str(&saved).expect("a passage saved before the cursor loads");
    assert_eq!(
        restored,
        Doors::Passing(Passage {
            contents: ContentsProgress::BeforeSet,
            pending_music: Vec::new(),
            ..passage
        })
    );
}

#[test]
fn a_saved_passage_keeps_its_contents_progress_and_pending_requests() {
    let passage = Passage {
        pending_music: fight_placement_music(),
        ..arriving(CONTENTS_WORK_FRAME, ContentsProgress::Population)
    };
    let saved = Doors::Passing(passage);
    assert_eq!(checkpointed(&saved), saved);
}

#[test]
fn an_after_key_no_field_takes_is_kept_for_rejection() {
    let after: AfterRecord = toml::from_str(
        r#"
phase = "Play"
her = ["0000.0000", "0000.0000"]
seen = ["0000", "0000"]
camera = ["0000.0000", "0000.0000"]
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
            map.next_value::<IgnoredAny>()?;
            keys.insert(key);
        }
        Ok(UnknownKeys(keys))
    }
}

impl<'de> Deserialize<'de> for UnknownKeys {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(UnknownKeysVisitor)
    }
}

#[derive(Serialize)]
enum SavedBeforeContents {
    Passing(PassageBeforeContents),
}

#[derive(Serialize)]
struct PassageBeforeContents {
    phase: Phase,
    door: Door,
    arrival: Option<Arrival>,
    slide_frames: u16,
}

fn pending_of(exports: &Exports) -> Option<(ContentsProgress, &[MusicRequest])> {
    progress_of(exports.doors())
}

fn fight_placement_music() -> Vec<MusicRequest> {
    vec![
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
    let vectors = vectors();
    let vector = named_vector(&vectors, "building-placement-music");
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
        pending_of(&exports),
        Some((ContentsProgress::BeforeSet, first.as_slice())),
        "the first accepted requests survive"
    );
}

#[test]
fn a_load_added_to_the_report_authorizes_nothing() {
    let vectors = vectors();
    let vector = named_vector(&vectors, "prepare");
    let mut exports = vector.step_alone(vector.start());
    assert_eq!(exports.report.load, None, "the step asks for no room");
    exports.report.load = Some(DoorwayId(5));
    let before: Option<(ContentsProgress, Vec<MusicRequest>)> =
        pending_of(&exports).map(|(held, pending)| (held, pending.to_vec()));
    assert_eq!(
        complete(&mut exports, &[MusicRequest::stop()]),
        Err(NotCompleted::NotAsked)
    );
    assert_eq!(
        pending_of(&exports).map(|(held, pending)| (held, pending.to_vec())),
        before,
        "nothing taken"
    );
}

#[test]
fn a_missing_or_mismatched_reply_is_refused() {
    let unchanged = (ContentsProgress::Population, vec![LAIR_SET_REQUEST]);
    let mut exports = asked_load_step();
    let pending = exports.room_load().expect("the asked load");
    assert_eq!(
        pending.loaded(None),
        Err(RoomLoadCompletionRefusal::Missing)
    );
    assert_eq!(
        exports.room_load().map(|load| load.doorway()),
        None,
        "spent"
    );

    let mut exports = asked_load_step();
    let pending = exports.room_load().expect("the asked load");
    let other = RoomLoadCompletion {
        doorway: DoorwayId(6),
        placement_music: vec![MusicRequest::stop()],
        pending_draws: 0,
    };
    assert_eq!(
        pending.loaded(Some(other)),
        Err(RoomLoadCompletionRefusal::OtherDoorway {
            asked: DoorwayId(5),
            completed: DoorwayId(6),
        })
    );
    assert_eq!(
        pending_of(&exports).map(|(held, pending)| (held, pending.to_vec())),
        Some(unchanged),
        "a refused reply leaves the passage's requests"
    );
    assert_eq!(
        exports.into_parts(),
        asked_load_step().into_parts(),
        "a refused reply leaves the doors, scene and report as they were"
    );
}

#[test]
fn a_reply_updates_only_the_passage_that_asked() {
    let untouched = asked_load_step();
    let mut exports = asked_load_step();
    let requests = fight_placement_music();
    assert_eq!(complete(&mut exports, &requests), Ok(()));
    let (untouched_doors, untouched_scene, untouched_report) = untouched.into_parts();
    let (doors, scene, report) = exports.into_parts();
    assert_eq!(scene, untouched_scene, "the scene");
    assert_eq!(report, untouched_report, "the report");
    let (Doors::Passing(asked), Doors::Passing(completed)) = (untouched_doors, doors) else {
        panic!("the asking step is a passage");
    };
    assert_eq!(
        completed,
        Passage {
            contents: ContentsProgress::BeforeSet,
            pending_music: requests,
            ..asked
        },
        "only the asked passage's progress changes"
    );
}
