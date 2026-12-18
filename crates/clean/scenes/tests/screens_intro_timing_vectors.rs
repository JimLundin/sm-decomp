#![cfg(test)]

use core::fmt::Debug;
use core::num::Wrapping;

use enum_map::EnumMap;
use render::light::{FadeCount, ScreenLight};
use render::{Colour, PALETTE_SLOTS, Palette};
use save_files::{Gear, NO_PLAY_TIME, PlayerProfile, RetainedWords, Stored, UnnamedParts};
use scenes::intro::state::{
    CaretScript, ClickTurn, FadingColours, FightHide, FightVisibility, Glows, IntroRoom,
    IntroStage, IntroState, PageScript, Pan, RoomTurnCheckpoint, ScriptPlace, StageWait, TextPlace,
};
use scenes::intro::{
    AdvancePress, CutPermissions, DissolveSets, EncounterReplies, Equipment, HandOn, HeldFrame,
    IntroContent, IntroCut, IntroCutEvent, IntroEntered, IntroEvent, IntroReport, IntroRoomPlay,
    IntroRoomTurn, IntroRoomTurned, IntroTiming, IntroWork, Language, Letter, Offer, PreparedFrame,
    Rules, SamusTurn, ScriptContext, Shows, Step, enter, take_cut,
};
use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};
use sound::{MusicHeard, MusicReply, MusicWaiting};
use types::options::Settings;
use types::program::{Frames, Program};
use types::save_files::{Binding, Control, default_controls};
use types::supplies::{Ammo, Stock};
use types::{
    ControllerButton, Pair, Parity, QueueAllowance, SoundIdentity, SoundLibrary, SoundRequest,
};

const LONG_HOLD: u16 = 100;
const PAGE_LETTER: char = 'A';
const REBOUND: Binding = Binding::Button(ControllerButton::Select);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    #[serde(rename = "vector")]
    _frames: IgnoredAny,
    timing_vector: Vec<TimingVector>,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Source {
    Recorded,
    Constructed,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TimingVector {
    id: String,
    #[serde(rename = "source")]
    _source: Source,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    entry: Option<EntryPart>,
    expected_entry: Option<ExpectedEntry>,
    initial: Option<Initial>,
    cuts: Option<Vec<CutPart>>,
    admission: Option<IgnoredAny>,
    expected_admission: Option<IgnoredAny>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EntryPart {
    binding: Control,
    durable_energy: u16,
    language: Language,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExpectedEntry {
    binding: Control,
    durable_energy: u16,
    waiting: Option<bool>,
    dark: Option<bool>,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
enum Pad {
    Press,
    Release,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "kebab-case")]
enum Work {
    Opening,
    FightStart,
    Fight,
    FightHide,
    Text,
    DiscoveryStart,
    Discovery,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
enum Pending {
    #[serde(rename = "")]
    Nothing,
    Room,
    Picture,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Initial {
    next: Work,
    pad: Option<Pad>,
    #[serde(rename = "stage_sounds")]
    _stage_sounds: Option<Vec<String>>,
    room_sounds: Option<Vec<String>>,
    text_sounds: Option<Vec<String>>,
    installed: Option<String>,
    prior_picture: Option<PictureRecord>,
    next_picture: Option<PictureRecord>,
    pending: Option<Pending>,
    stage: Option<IntroStage>,
    track_waits: Option<bool>,
    fight_visible: Option<bool>,
    prior_parity: Option<u8>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CutPart {
    offer: [bool; 3],
    restore: Option<bool>,
    pad: Option<Pad>,
    track_waits: Option<bool>,
    next_picture: Option<PictureRecord>,
    expect: Expect,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Expect {
    draw: Option<usize>,
    install: Option<String>,
    turn: Option<usize>,
    publish: Option<usize>,
    sample: Option<Pad>,
    order: Option<Vec<String>>,
    sounds: Option<Vec<String>>,
    pending: Option<Pending>,
    shown: Option<PictureRecord>,
    refused: Option<bool>,
    loan: Option<bool>,
    actor: Option<usize>,
    weapons: Option<usize>,
    health: Option<usize>,
    actor_picture: Option<bool>,
    parity: Option<u8>,
}

#[derive(Deserialize, Clone, Copy, Debug, Default)]
#[serde(deny_unknown_fields)]
struct PictureRecord {
    colour: Option<u16>,
    sprite: Option<u16>,
    page: Option<u8>,
    text_cleared: Option<bool>,
    stage: Option<IntroStage>,
    fade: Option<u16>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
struct RoomPicture {
    colour: u16,
    sprite: u16,
}

impl RoomPicture {
    fn of(record: Option<PictureRecord>) -> Option<Self> {
        let record = record?;
        Some(Self {
            colour: record.colour?,
            sprite: record.sprite?,
        })
    }
}

const SOUND_IDENTITIES: [SoundIdentity; 4] = [
    SoundIdentity::SpinEnded,
    SoundIdentity::ScrewAttackEnded,
    SoundIdentity::SamusLandedOrWallJumped,
    SoundIdentity::SamusLandedHard,
];

struct Room {
    sounds: Vec<(SoundRequest, String)>,
    picture: RoomPicture,
}

impl IntroRoomPlay for Room {
    type Picture = RoomPicture;

    fn turn(&mut self, _turn: IntroRoomTurn) -> IntroRoomTurned<Self::Picture> {
        IntroRoomTurned {
            replies: EncounterReplies::QUIET,
            sounds: self.sounds.iter().map(|(sound, _)| *sound).collect(),
            picture: self.picture,
        }
    }
}

fn room_sounds(names: &[String]) -> Vec<(SoundRequest, String)> {
    names
        .iter()
        .zip(SOUND_IDENTITIES)
        .map(|(name, identity)| {
            let sound = SoundRequest {
                identity,
                library: SoundLibrary::Library3,
                queue_allowance: QueueAllowance(0),
            };
            (sound, name.clone())
        })
        .collect()
}

fn long_show(shows: Shows) -> Step {
    Step::Show {
        shows,
        hold: Frames::new(LONG_HOLD).unwrap(),
    }
}

fn content() -> IntroContent {
    let held = || Program(Vec::from([long_show(Shows::Nothing)]));
    let mut pages = EnumMap::from_fn(|_| held());
    pages[PageScript::One] = Program(Vec::from([long_show(Shows::Text(Letter {
        glyph: PAGE_LETTER,
        at: TextPlace { column: 2, row: 3 },
    }))]));
    IntroContent {
        pages,
        eyes: EnumMap::from_fn(|_| held()),
        baby: EnumMap::from_fn(|_| held()),
        caret: EnumMap::from_fn(|_| held()),
        full: Palette([Colour::BLACK; PALETTE_SLOTS]),
        sets: EnumMap::from_fn(|_| DissolveSets {
            dims: Vec::new(),
            brightens: Vec::new(),
        }),
        text: Vec::new(),
        caret_colours: Vec::new(),
        caret_home: Pair {
            x: Wrapping(8),
            y: Wrapping(16),
        },
    }
}

const fn work_stage(work: Work) -> (IntroStage, u16) {
    match work {
        Work::Opening => (IntroStage::Begins, 0),
        Work::FightStart => (IntroStage::PageOneWaits, 0),
        Work::Fight => (IntroStage::Fight, u16::MAX),
        Work::FightHide => (IntroStage::OutOfFight, 1),
        Work::Text => (IntroStage::Text, u16::MAX),
        Work::DiscoveryStart => (IntroStage::PageTwoWaits, u16::MAX),
        Work::Discovery => (IntroStage::Discovery, u16::MAX),
    }
}

const fn work_pad(work: Work) -> Pad {
    match work {
        Work::FightStart | Work::DiscoveryStart => Pad::Press,
        Work::Opening | Work::Fight | Work::FightHide | Work::Text | Work::Discovery => {
            Pad::Release
        }
    }
}

fn scene(initial: &Initial) -> IntroState {
    let (stage, dissolve) = work_stage(initial.next);
    let page = match (
        initial.prior_picture.and_then(|p| p.page),
        &initial.text_sounds,
    ) {
        (_, Some(_)) => Some(ScriptPlace::start(PageScript::One)),
        (Some(page), None) => Some(ScriptPlace::start(page_script(page))),
        (None, None) => None,
    };
    IntroState {
        stage: initial.stage.unwrap_or(stage),
        wait: StageWait::ZERO,
        colours: FadingColours::still_black(),
        dissolve,
        pan: Pan::AT_REST,
        height: 0,
        fight: if initial.fight_visible.unwrap_or(true) {
            FightVisibility::InFront
        } else {
            FightVisibility::Hidden
        },
        baby: None,
        page,
        eyes: None,
        caret: Some(scenes::intro::state::Caret {
            place: Pair {
                x: Wrapping(8),
                y: Wrapping(16),
            },
            script: ScriptPlace::start(CaretScript::Steady),
        }),
        glows: Glows::none(),
        click: ClickTurn::Off,
        brightness: ScreenLight::FULL,
        fade: FadeCount::ZERO,
    }
}

fn page_script(page: u8) -> PageScript {
    match page {
        1 => PageScript::One,
        2 => PageScript::Two,
        3 => PageScript::Three,
        4 => PageScript::Four,
        5 => PageScript::Five,
        6 => PageScript::Six,
        _ => panic!("no page {page}"),
    }
}

fn page_number(page: PageScript) -> u8 {
    match page {
        PageScript::One => 1,
        PageScript::Two => 2,
        PageScript::Three => 3,
        PageScript::Four => 4,
        PageScript::Five => 5,
        PageScript::Six => 6,
    }
}

fn room_named(name: &str) -> Option<IntroRoom> {
    match name {
        "" => None,
        "fight" => Some(IntroRoom::Fight),
        "discovery" => Some(IntroRoom::Discovery),
        _ => panic!("no room {name}"),
    }
}

const fn room_name(room: IntroRoom) -> &'static str {
    match room {
        IntroRoom::Fight => "fight",
        IntroRoom::Discovery => "discovery",
    }
}

const UNNAMED_PICTURE: RoomPicture = RoomPicture {
    colour: 0,
    sprite: 0,
};

type Timing = IntroTiming<RoomPicture>;
type Prepared = PreparedFrame<RoomPicture>;
type Event = IntroCutEvent<RoomPicture>;

fn timing(initial: &Initial) -> Timing {
    let scene = scene(initial);
    let work = match initial.pending.unwrap_or(Pending::Nothing) {
        Pending::Nothing => IntroWork::AtRest,
        Pending::Room => IntroWork::AwaitingRoom {
            room: scene.stage.room().expect("pending room work names a room"),
            frame: Box::new(HeldFrame {
                stage_step: IntroReport::empty(),
                turn: RoomTurnCheckpoint {
                    hide: FightHide::NotAsked,
                },
            }),
        },
        Pending::Picture => IntroWork::AwaitingPublication(Box::new(PreparedFrame {
            scene: scene.clone(),
            report: IntroReport::empty(),
            room: RoomPicture::of(initial.next_picture),
        })),
    };
    IntroTiming {
        scene,
        room: initial.installed.as_deref().and_then(room_named),
        work,
    }
}

fn permissions(offer: [bool; 3]) -> CutPermissions {
    let [new_work, room_advance, publication] = offer.map(|offered| {
        if offered {
            Offer::Offered
        } else {
            Offer::Withheld
        }
    });
    CutPermissions {
        new_work,
        room_advance,
        publication,
    }
}

const fn pressed(pad: Pad) -> AdvancePress {
    match pad {
        Pad::Press => AdvancePress::Any,
        Pad::Release => AdvancePress::None,
    }
}

const fn pad_of(pressed: AdvancePress) -> Pad {
    match pressed {
        AdvancePress::Any => Pad::Press,
        AdvancePress::None => Pad::Release,
    }
}

const fn music(waiting: MusicWaiting) -> MusicReply {
    MusicReply {
        waiting,
        set: None,
        track: MusicHeard::Silence,
    }
}

const fn parity_number(parity: Parity) -> u8 {
    match parity {
        Parity::Even => 0,
        Parity::Odd => 1,
    }
}

enum Shown {
    Prior(PictureRecord),
    Published(Box<Prepared>),
}

impl Shown {
    fn record(&self) -> PictureRecord {
        match self {
            Self::Prior(record) => *record,
            Self::Published(frame) => PictureRecord {
                colour: frame.room.map(|picture| picture.colour),
                sprite: frame.room.map(|picture| picture.sprite),
                page: frame.scene.page.map(|page| page_number(page.script)),
                text_cleared: Some(frame.report.events.contains(&IntroEvent::TextCleared)),
                stage: Some(frame.scene.stage),
                fade: Some(frame.scene.fade.get()),
            },
        }
    }
}

struct Failures<'a> {
    id: &'a str,
    found: Vec<String>,
}

impl Failures<'_> {
    fn check<T: PartialEq + Debug>(&mut self, what: &str, expected: Option<T>, actual: &T) {
        if let Some(expected) = expected
            && &expected != actual
        {
            self.found.push(format!(
                "{} {what}: expected {expected:?}, got {actual:?}",
                self.id
            ));
        }
    }
}

fn check_shown(failures: &mut Failures, expected: Option<PictureRecord>, shown: &Shown) {
    let Some(expected) = expected else {
        return;
    };
    let actual = shown.record();
    failures.check("shown colour", expected.colour.map(Some), &actual.colour);
    failures.check("shown sprite", expected.sprite.map(Some), &actual.sprite);
    failures.check("shown page", expected.page.map(Some), &actual.page);
    failures.check(
        "shown text cleared",
        expected.text_cleared,
        &actual.text_cleared.unwrap_or(false),
    );
    failures.check("shown stage", expected.stage.map(Some), &actual.stage);
    failures.check("shown fade", expected.fade.map(Some), &actual.fade);
}

fn count(events: &[Event], matches: fn(&Event) -> bool) -> usize {
    events.iter().filter(|event| matches(event)).count()
}

fn samus_plays(event: &Event) -> bool {
    matches!(
        event,
        IntroCutEvent::RoomTurned(IntroRoomTurn::Fight {
            samus: SamusTurn::Plays,
            ..
        })
    )
}

fn order_name(event: &Event) -> Option<&'static str> {
    match event {
        IntroCutEvent::Sampled { .. } => Some("sample"),
        IntroCutEvent::DrawAsked => Some("draw"),
        IntroCutEvent::Installed(_) => Some("install"),
        IntroCutEvent::RoomTurned(_) => Some("turn"),
        IntroCutEvent::Published(_) => Some("publish"),
        IntroCutEvent::Scene(_)
        | IntroCutEvent::Music(_)
        | IntroCutEvent::RoomRefused(_)
        | IntroCutEvent::RoomSound(_) => None,
    }
}

fn sound_name(event: &Event, room: &Room) -> Option<String> {
    match event {
        IntroCutEvent::Music(_) => Some("music".to_owned()),
        IntroCutEvent::Scene(IntroEvent::Click) => Some("click".to_owned()),
        IntroCutEvent::RoomSound(sound) => room
            .sounds
            .iter()
            .find(|(named, _)| named == sound)
            .map(|(_, name)| name.clone()),
        IntroCutEvent::Sampled { .. }
        | IntroCutEvent::DrawAsked
        | IntroCutEvent::Scene(_)
        | IntroCutEvent::Installed(_)
        | IntroCutEvent::RoomRefused(_)
        | IntroCutEvent::RoomTurned(_)
        | IntroCutEvent::Published(_) => None,
    }
}

const fn pending<Picture>(work: &IntroWork<Picture>) -> Pending {
    match work {
        IntroWork::AtRest => Pending::Nothing,
        IntroWork::AwaitingRoom { .. } => Pending::Room,
        IntroWork::AwaitingPublication(_) => Pending::Picture,
    }
}

fn restored(state: &Timing, failures: &mut Failures) -> Timing {
    let saved = toml::to_string(state).expect("the timing saves");
    let loaded: Timing = toml::from_str(&saved).expect("the saved timing reads");
    failures.check("restored timing", Some(state.clone()), &loaded);
    loaded
}

struct Run {
    state: Timing,
    room: Room,
    pad: Pad,
    track_waits: MusicWaiting,
    frame_count: Parity,
    sample: Option<Pad>,
    shown: Shown,
}

fn run_cuts(vector: &TimingVector, initial: &Initial, failures: &mut Failures) {
    let scene = content();
    let script = ScriptContext {
        content: &scene,
        rules: Rules::REFERENCE,
    };
    let mut run = Run {
        state: timing(initial),
        room: Room {
            sounds: room_sounds(initial.room_sounds.as_deref().unwrap_or_default()),
            picture: RoomPicture::of(initial.next_picture).unwrap_or(UNNAMED_PICTURE),
        },
        pad: initial.pad.unwrap_or_else(|| work_pad(initial.next)),
        track_waits: MusicWaiting::from(initial.track_waits.unwrap_or(false)),
        frame_count: if initial.prior_parity == Some(1) {
            Parity::Odd
        } else {
            Parity::Even
        },
        sample: None,
        shown: Shown::Prior(initial.prior_picture.unwrap_or_default()),
    };
    for cut in vector.cuts.as_deref().unwrap_or_default() {
        if cut.restore == Some(true) {
            run.state = restored(&run.state, failures);
        }
        run.pad = cut.pad.unwrap_or(run.pad);
        run.track_waits = cut.track_waits.map_or(run.track_waits, MusicWaiting::from);
        if let Some(next) = RoomPicture::of(cut.next_picture) {
            run.room.picture = next;
        }
        let taken = IntroCut {
            permissions: permissions(cut.offer),
            pressed: pressed(run.pad),
            music: music(run.track_waits),
            frame_count: run.frame_count,
        };
        let events = take_cut(&mut run.state, &taken, script, &mut run.room);
        check_cut(failures, &cut.expect, &events, &mut run);
    }
}

fn check_cut(failures: &mut Failures, expect: &Expect, events: &[Event], run: &mut Run) {
    for event in events {
        if let IntroCutEvent::Sampled { pressed, .. } = event {
            run.sample = Some(pad_of(*pressed));
        }
        if let IntroCutEvent::Published(frame) = event {
            run.shown = Shown::Published(frame.clone());
        }
    }
    failures.check(
        "draws",
        expect.draw,
        &count(events, |e| matches!(e, IntroCutEvent::DrawAsked)),
    );
    let installed: Vec<&str> = events
        .iter()
        .filter_map(|event| {
            let IntroCutEvent::Installed(room) = event else {
                return None;
            };
            Some(room_name(*room))
        })
        .collect();
    failures.check("install", expect.install.clone(), &installed.concat());
    let turns = count(events, |e| matches!(e, IntroCutEvent::RoomTurned(_)));
    failures.check("turns", expect.turn, &turns);
    let published = count(events, |e| matches!(e, IntroCutEvent::Published(_)));
    failures.check("publications", expect.publish, &published);
    failures.check("sample", expect.sample.map(Some), &run.sample);
    let order: Vec<String> = events
        .iter()
        .filter_map(order_name)
        .map(str::to_owned)
        .collect();
    failures.check("order", expect.order.clone(), &order);
    let sounds: Vec<String> = events
        .iter()
        .filter_map(|event| sound_name(event, &run.room))
        .collect();
    failures.check("sounds", expect.sounds.clone(), &sounds);
    failures.check("pending", expect.pending, &pending(&run.state.work));
    check_shown(failures, expect.shown, &run.shown);
    let refused = events
        .iter()
        .any(|event| matches!(event, IntroCutEvent::RoomRefused(_)));
    failures.check("refused", expect.refused, &refused);
    let lent = IntroCutEvent::Scene(IntroEvent::EquipmentSet(Equipment::LENT));
    failures.check("loan", expect.loan, &events.contains(&lent));
    let plays = count(events, samus_plays);
    failures.check("actor turns", expect.actor, &plays);
    failures.check("weapon turns", expect.weapons, &plays);
    failures.check("health ticks", expect.health, &plays);
    check_fight(failures, expect, events, run);
}

fn check_fight(failures: &mut Failures, expect: &Expect, events: &[Event], run: &Run) {
    let parity = events.iter().find_map(|event| {
        let IntroCutEvent::RoomTurned(IntroRoomTurn::Fight { encounter, .. }) = event else {
            return None;
        };
        Some(parity_number(*encounter))
    });
    failures.check("encounter parity", expect.parity.map(Some), &parity);
    let prepared = match (&run.state.work, &run.shown) {
        (IntroWork::AwaitingPublication(frame), _) | (_, Shown::Published(frame)) => {
            Some(frame.scene.fight == FightVisibility::InFront)
        }
        (IntroWork::AtRest | IntroWork::AwaitingRoom { .. }, Shown::Prior(_)) => None,
    };
    failures.check("actor picture", expect.actor_picture.map(Some), &prepared);
}

fn profile(entry: &EntryPart) -> PlayerProfile {
    let no_gear = Gear {
        items: EnumMap::default(),
        beams: EnumMap::default(),
        unnamed: UnnamedParts::NONE,
    };
    let mut controls = default_controls();
    controls[entry.binding] = REBOUND;
    PlayerProfile {
        owned: no_gear,
        in_use: no_gear,
        controls,
        directions: EnumMap::from_fn(|_| REBOUND),
        settings: Settings::default(),
        energy: Stock {
            count: entry.durable_energy,
            capacity: entry.durable_energy,
        },
        reserves: Stock::EMPTY,
        reserve_mode: Stored::Known(types::supplies::ReserveMode::NoTank),
        spare_supply_word: 0,
        ammunition: EnumMap::from_fn(|_: Ammo| Stock::EMPTY),
        weapon: Stored::Known(None),
        play_time: NO_PLAY_TIME,
        placement_disabled: 0,
        startup_word: 0,
        retained: RetainedWords(Vec::new()),
    }
}

fn check_entry(failures: &mut Failures, entry: &EntryPart, expected: &ExpectedEntry) {
    let hand_on = HandOn {
        settings: Settings {
            language: entry.language,
            ..Settings::default()
        },
        profile: Box::new(profile(entry)),
    };
    let Ok(IntroEntered::<()> { timing, samus }) = enter(&hand_on) else {
        failures
            .found
            .push(format!("{}: the entry is refused", failures.id));
        return;
    };
    failures.check("binding", Some(REBOUND), &samus.controls[expected.binding]);
    let waiting = match samus.samus {
        player::intro_entry::state::Presence::Waiting { energy } => Some(energy),
        player::intro_entry::state::Presence::Created { .. } => None,
    };
    failures.check("waiting", expected.waiting, &waiting.is_some());
    failures.check(
        "durable energy",
        Some(Some(expected.durable_energy)),
        &waiting,
    );
    let dark =
        timing.scene.brightness == ScreenLight::BLACK && timing.scene.stage == IntroStage::Begins;
    failures.check("dark", expected.dark, &dark);
    failures.check("work", Some(Pending::Nothing), &pending(&timing.work));
}

fn run(vector: &TimingVector) -> Vec<String> {
    let mut failures = Failures {
        id: &vector.id,
        found: Vec::new(),
    };
    if let (Some(entry), Some(expected)) = (&vector.entry, &vector.expected_entry) {
        check_entry(&mut failures, entry, expected);
    }
    if let Some(initial) = &vector.initial {
        run_cuts(vector, initial, &mut failures);
    }
    failures.found
}

#[test]
fn every_timing_vector_passes() {
    let file: VectorFile = toml::from_str(&vector_file::read("screens-intro").unwrap())
        .expect("the vector file reads");
    let (admissions, scene): (Vec<_>, Vec<_>) = file
        .timing_vector
        .iter()
        .partition(|vector| vector.admission.is_some());
    assert!(!scene.is_empty());
    assert!(
        admissions
            .iter()
            .all(|vector| vector.expected_admission.is_some()),
        "an admission vector states what it admits"
    );
    assert!(
        scene
            .iter()
            .all(|vector| vector.initial.is_some() != vector.entry.is_some()),
        "a scene timing vector has cuts or an entry"
    );
    let failures: Vec<String> = scene.into_iter().flat_map(run).collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
