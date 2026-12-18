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
    Installation, IntroContent, IntroCut, IntroCutEvent, IntroEntered, IntroEvent,
    IntroInstallation, IntroReport, IntroRoomContext, IntroRoomPlay, IntroRoomTurn,
    IntroRoomTurned, IntroTiming, IntroWork, Language, Letter, Offer, PreparedFrame,
    RoomContributions, RoomPicture, Rules, SamusTurn, ScriptContext, Shows, Step, enter, take_cut,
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
}

/// The one shape a timing case may take.
enum Case<'v> {
    Entry(&'v EntryPart, &'v ExpectedEntry),
    Scene(&'v Initial, &'v [CutPart]),
}

impl TimingVector {
    fn case(&self) -> Result<Case<'_>, String> {
        let entry = self.entry.is_some() || self.expected_entry.is_some();
        let scene = self.initial.is_some() || self.cuts.is_some();
        let refused = |why: &str| Err(format!("{}: {why}", self.id));
        match (entry, scene) {
            (true, false) => match (&self.entry, &self.expected_entry) {
                (Some(entry), Some(expected)) => Ok(Case::Entry(entry, expected)),
                _ => refused("an entry case supplies entry and expected_entry"),
            },
            (false, true) => match (&self.initial, self.cuts.as_deref()) {
                (Some(initial), Some(cuts))
                    if !cuts.is_empty()
                        && cuts.iter().all(|cut| cut.expect != Expect::default()) =>
                {
                    Ok(Case::Scene(initial, cuts))
                }
                _ => refused("a scene case has an initial state and cuts that each assert"),
            },
            _ => refused("a case is exactly one of entry or scene"),
        }
    }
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

#[derive(Deserialize, Default, PartialEq)]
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

#[derive(Deserialize, Clone, Copy, Debug, Default, PartialEq)]
#[serde(deny_unknown_fields)]
struct PictureRecord {
    colour: Option<u16>,
    sprite: Option<u16>,
    page: Option<u8>,
    text_cleared: Option<bool>,
    stage: Option<IntroStage>,
    fade: Option<u16>,
}

/// The encounter's invented art: the colour and sprite a picture record names.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
struct EncounterArt {
    colour: u16,
    sprite: u16,
}

impl EncounterArt {
    fn of(record: Option<PictureRecord>) -> Option<Self> {
        let record = record?;
        Some(Self {
            colour: record.colour?,
            sprite: record.sprite?,
        })
    }
}

/// One contribution the fixture's room draws, so a picture says which parts it holds.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum Drawn {
    Encounter(EncounterArt),
    Samus,
    Shots,
}

fn every_contribution(art: EncounterArt) -> RoomPicture<Drawn> {
    RoomPicture {
        encounter: Drawn::Encounter(art),
        samus: Some(Drawn::Samus),
        shots: Some(Drawn::Shots),
    }
}

const fn art_of(picture: &RoomPicture<Drawn>) -> Option<EncounterArt> {
    match picture.encounter {
        Drawn::Encounter(art) => Some(art),
        Drawn::Samus | Drawn::Shots => None,
    }
}

const SOUND_IDENTITIES: [SoundIdentity; 4] = [
    SoundIdentity::SpinEnded,
    SoundIdentity::ScrewAttackEnded,
    SoundIdentity::SamusLandedOrWallJumped,
    SoundIdentity::SamusLandedHard,
];

/// What the Intro asked of the room's owner, in the order it asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Call {
    Install(IntroInstallation),
    Turn(IntroRoom),
}

impl Call {
    const fn name(self) -> &'static str {
        match self {
            Self::Install(_) => "install",
            Self::Turn(_) => "turn",
        }
    }

    const fn room(self) -> IntroRoom {
        match self {
            Self::Install(request) => request.room(),
            Self::Turn(room) => room,
        }
    }
}

/// The room's owner. It keeps its own installed room apart from the Intro's checkpoint, and
/// records a turn of a room it never accepted.
struct Room {
    sounds: Vec<(SoundRequest, String)>,
    art: EncounterArt,
    answer: Installation,
    installed: Option<IntroRoom>,
    calls: Vec<Call>,
    untimely: Vec<Call>,
    /// Whether the owner plays a turn it is asked for, or refuses it as work it can't do.
    turns: Installation,
    /// Each turn's scene dissolve and the stage step's requests it answers.
    heard: Vec<(u16, Vec<IntroEvent>)>,
}

const fn turned_room(turn: IntroRoomTurn) -> IntroRoom {
    match turn {
        IntroRoomTurn::Fight { .. } => IntroRoom::Fight,
        IntroRoomTurn::Discovery => IntroRoom::Discovery,
    }
}

impl IntroRoomPlay for Room {
    type Picture = Drawn;
    /// The room whose turn the owner can't play.
    type Refusal = IntroRoom;

    fn install(&mut self, request: IntroInstallation) -> Installation {
        self.calls.push(Call::Install(request));
        if self.answer == Installation::Accepted {
            self.installed = Some(request.room());
        }
        self.answer
    }

    fn turn(
        &mut self,
        turn: IntroRoomTurn,
        context: IntroRoomContext<'_>,
    ) -> Result<IntroRoomTurned<Self::Picture>, Self::Refusal> {
        let call = Call::Turn(turned_room(turn));
        self.calls.push(call);
        if self.installed != Some(turned_room(turn)) {
            self.untimely.push(call);
        }
        self.heard
            .push((context.scene.dissolve, context.report.events.clone()));
        if self.turns == Installation::Refused {
            return Err(turned_room(turn));
        }
        Ok(IntroRoomTurned {
            replies: EncounterReplies::QUIET,
            sounds: self.sounds.iter().map(|(sound, _)| *sound).collect(),
            picture: RoomContributions {
                encounter: Drawn::Encounter(self.art),
                samus: Drawn::Samus,
                shots: Drawn::Shots,
            },
        })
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

const UNNAMED_ART: EncounterArt = EncounterArt {
    colour: 0,
    sprite: 0,
};

type Timing = IntroTiming<Drawn>;
type Prepared = PreparedFrame<Drawn>;
type Event = IntroCutEvent<Drawn>;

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
            room: EncounterArt::of(initial.next_picture).map(every_contribution),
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
                colour: frame.room.as_ref().and_then(art_of).map(|art| art.colour),
                sprite: frame.room.as_ref().and_then(art_of).map(|art| art.sprite),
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
        | IntroCutEvent::InstallationRefused(_)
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
        | IntroCutEvent::InstallationRefused(_)
        | IntroCutEvent::RoomRefused(_)
        | IntroCutEvent::RoomTurned(_)
        | IntroCutEvent::Published(_) => None,
    }
}

/// The call each returned event says the room's owner received, by its name and room.
const fn call_reported(event: &Event) -> Option<(&'static str, IntroRoom)> {
    match event {
        IntroCutEvent::Installed(room) | IntroCutEvent::InstallationRefused(room) => {
            Some(("install", *room))
        }
        IntroCutEvent::RoomTurned(turn) => Some(("turn", turned_room(*turn))),
        IntroCutEvent::Sampled { .. }
        | IntroCutEvent::DrawAsked
        | IntroCutEvent::Scene(_)
        | IntroCutEvent::Music(_)
        | IntroCutEvent::RoomRefused(_)
        | IntroCutEvent::RoomSound(_)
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

/// One cut's returned events and the calls the room's owner received while it was taken.
struct CutTaken {
    events: Vec<Event>,
    calls: Vec<Call>,
}

fn run_cuts(
    initial: &Initial,
    cuts: &[CutPart],
    answer: Installation,
    failures: &mut Failures,
) -> Vec<CutTaken> {
    let scene = content();
    let script = ScriptContext {
        content: &scene,
        rules: Rules::REFERENCE,
    };
    let installed = initial.installed.as_deref().and_then(room_named);
    let default_pad = work_pad(initial.next);
    let mut run = Run {
        state: timing(initial),
        room: Room {
            sounds: room_sounds(initial.room_sounds.as_deref().unwrap_or_default()),
            art: EncounterArt::of(initial.next_picture).unwrap_or(UNNAMED_ART),
            answer,
            installed,
            calls: Vec::new(),
            untimely: Vec::new(),
            turns: Installation::Accepted,
            heard: Vec::new(),
        },
        pad: initial.pad.unwrap_or(default_pad),
        track_waits: MusicWaiting::from(initial.track_waits.unwrap_or(false)),
        frame_count: if initial.prior_parity == Some(1) {
            Parity::Odd
        } else {
            Parity::Even
        },
        sample: None,
        shown: Shown::Prior(initial.prior_picture.unwrap_or_default()),
    };
    let mut taken_cuts = Vec::new();
    for cut in cuts {
        if cut.restore == Some(true) {
            run.state = restored(&run.state, failures);
        }
        run.pad = cut.pad.unwrap_or(run.pad);
        if let Some(waiting) = cut.track_waits {
            run.track_waits = waiting.into();
        }
        if let Some(next) = EncounterArt::of(cut.next_picture) {
            run.room.art = next;
        }
        let taken = IntroCut {
            permissions: permissions(cut.offer),
            pressed: pressed(run.pad),
            music: music(run.track_waits),
            frame_count: run.frame_count,
        };
        let events = take_cut(&mut run.state, &taken, script, &mut run.room);
        let calls = core::mem::take(&mut run.room.calls);
        check_calls(failures, &cut.expect, &events, &calls);
        check_cut(failures, &cut.expect, &events, &mut run);
        taken_cuts.push(CutTaken { events, calls });
    }
    failures.check("untimely room calls", Some(Vec::new()), &run.room.untimely);
    taken_cuts
}

/// Checks what the room's owner itself received, beyond what the Intro returned: installs
/// and turns in the stated order, each one also reported by an event.
fn check_calls(failures: &mut Failures, expect: &Expect, events: &[Event], calls: &[Call]) {
    let reported: Vec<(&str, IntroRoom)> = events.iter().filter_map(call_reported).collect();
    let received: Vec<(&str, IntroRoom)> = calls
        .iter()
        .map(|call| (call.name(), call.room()))
        .collect();
    failures.check("calls reported", Some(received), &reported);
    let names: Vec<String> = calls.iter().map(|call| call.name().to_owned()).collect();
    let stated = expect.order.as_ref().map(|order| {
        order
            .iter()
            .filter(|name| matches!(name.as_str(), "install" | "turn"))
            .cloned()
            .collect::<Vec<_>>()
    });
    failures.check("room call order", stated, &names);
    let installs: Vec<&str> = calls
        .iter()
        .filter_map(|call| match call {
            Call::Install(request) => Some(room_name(request.room())),
            Call::Turn(_) => None,
        })
        .collect();
    failures.check("room installs", expect.install.clone(), &installs.concat());
    let turns = calls
        .iter()
        .filter(|call| matches!(call, Call::Turn(_)))
        .count();
    failures.check("room turns", expect.turn, &turns);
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
    let Some(expected) = expect.actor_picture.map(ActorPicture::from) else {
        return;
    };
    if let IntroWork::AwaitingPublication(frame) = &run.state.work {
        check_contributions(failures, "prepared", expected, frame);
    }
    match &run.shown {
        Shown::Published(frame) => check_contributions(failures, "shown", expected, frame),
        Shown::Prior(_) if matches!(run.state.work, IntroWork::AwaitingPublication(_)) => {}
        Shown::Prior(_) => failures.found.push(format!(
            "{}: no prepared or shown room picture",
            failures.id
        )),
    }
}

/// Whether a vector expects Samus and her shots in the room picture.
#[derive(Clone, Copy)]
enum ActorPicture {
    Shown,
    Suppressed,
}

impl From<bool> for ActorPicture {
    fn from(shown: bool) -> Self {
        if shown { Self::Shown } else { Self::Suppressed }
    }
}

impl ActorPicture {
    const fn holds(self, part: Drawn) -> Option<Drawn> {
        match self {
            Self::Shown => Some(part),
            Self::Suppressed => None,
        }
    }
}

/// Checks the contributions a room picture actually holds: Samus and her shots both shown or
/// both suppressed, and the encounter's art kept either way.
fn check_contributions(
    failures: &mut Failures,
    which: &str,
    expected: ActorPicture,
    frame: &Prepared,
) {
    let Some(picture) = &frame.room else {
        failures.found.push(format!(
            "{} {which}: the frame has no room picture",
            failures.id
        ));
        return;
    };
    let samus = expected.holds(Drawn::Samus);
    failures.check(&format!("{which} samus"), Some(samus), &picture.samus);
    let shots = expected.holds(Drawn::Shots);
    failures.check(&format!("{which} shots"), Some(shots), &picture.shots);
    failures.check(
        &format!("{which} encounter kept"),
        Some(true),
        &art_of(picture).is_some(),
    );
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
    match vector.case() {
        Ok(Case::Entry(entry, expected)) => check_entry(&mut failures, entry, expected),
        Ok(Case::Scene(initial, cuts)) => {
            run_cuts(initial, cuts, Installation::Accepted, &mut failures);
        }
        Err(shape) => failures.found.push(shape),
    }
    failures.found
}

fn timing_vectors() -> Vec<TimingVector> {
    let file: VectorFile = toml::from_str(&vector_file::read("screens-intro").unwrap())
        .expect("the vector file reads");
    file.timing_vector
}

#[test]
fn every_timing_vector_passes() {
    let vectors = timing_vectors();
    assert!(
        vectors
            .iter()
            .any(|vector| matches!(vector.case(), Ok(Case::Scene(..)))),
        "the file holds scene timing vectors"
    );
    let failures: Vec<String> = vectors.iter().flat_map(run).collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

fn bare_cut(offer: [bool; 3]) -> CutPart {
    CutPart {
        offer,
        restore: None,
        pad: None,
        track_waits: None,
        next_picture: None,
        expect: Expect::default(),
    }
}

/// C-uninterrupted's start, with every permission on one cut, against an owner that accepts or
/// refuses the fight's installation.
fn fight_start_on_one_cut(answer: Installation) -> (CutTaken, Vec<String>) {
    let vectors = timing_vectors();
    let start = vectors
        .iter()
        .find(|vector| vector.id == "C-uninterrupted")
        .expect("the file holds C-uninterrupted");
    let Ok(Case::Scene(initial, _)) = start.case() else {
        panic!("C-uninterrupted is a scene case");
    };
    let mut failures = Failures {
        id: &start.id,
        found: Vec::new(),
    };
    let mut taken = run_cuts(initial, &[bare_cut([true; 3])], answer, &mut failures);
    (taken.remove(0), failures.found)
}

// Spec: IntroRoomAdvances, Order that matters across cuts.
#[test]
fn an_accepted_installation_precedes_the_turn_on_one_cut() {
    let (taken, failures) = fight_start_on_one_cut(Installation::Accepted);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert_eq!(
        taken.calls,
        [
            Call::Install(IntroInstallation::Fight { height: 0 }),
            Call::Turn(IntroRoom::Fight)
        ]
    );
}

/// The picture's height page 1 stands at, which the fight starts from (`PageOneIsMadeReady`).
const PAGE_ONE_HEIGHT: i16 = 8;

// Spec: IntroWorkBegins, IntroRoomAdvances, BattleBegins. The press at page 1's wait starts
// the fight from page 1's settled picture. The room's owner receives that height with the
// installation, before the fight's first turn, and the background keeps its position.
#[test]
fn the_fight_starts_from_the_current_picture_height() {
    let vectors = timing_vectors();
    let start = vectors
        .iter()
        .find(|vector| vector.id == "C-uninterrupted")
        .expect("the file holds C-uninterrupted");
    let Ok(Case::Scene(initial, _)) = start.case() else {
        panic!("C-uninterrupted is a scene case");
    };
    let mut state = timing(initial);
    state.scene.height = PAGE_ONE_HEIGHT;
    let mut room = Room {
        sounds: Vec::new(),
        art: UNNAMED_ART,
        answer: Installation::Accepted,
        installed: None,
        calls: Vec::new(),
        untimely: Vec::new(),
        turns: Installation::Accepted,
        heard: Vec::new(),
    };
    let content = content();
    let cut = IntroCut {
        permissions: permissions([true; 3]),
        pressed: AdvancePress::Any,
        music: music(MusicWaiting::from(false)),
        frame_count: Parity::Even,
    };
    let script = ScriptContext {
        content: &content,
        rules: Rules::REFERENCE,
    };
    let events = take_cut(&mut state, &cut, script, &mut room);
    assert_eq!(
        room.calls,
        [
            Call::Install(IntroInstallation::Fight {
                height: PAGE_ONE_HEIGHT
            }),
            Call::Turn(IntroRoom::Fight)
        ]
    );
    assert_eq!(room.untimely, []);
    let shown = events.iter().find_map(|event| {
        let IntroCutEvent::Published(frame) = event else {
            return None;
        };
        Some(frame.scene.height)
    });
    assert_eq!(shown, Some(PAGE_ONE_HEIGHT));
}

// Spec: IntroRoomAdvances. A refused installation leaves no installed room, so the room's
// owner is asked for no turn and the frame keeps waiting for its room.
#[test]
fn a_refused_installation_takes_no_turn_on_one_cut() {
    let (taken, failures) = fight_start_on_one_cut(Installation::Refused);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert_eq!(
        taken.calls,
        [Call::Install(IntroInstallation::Fight { height: 0 })]
    );
    assert!(
        taken
            .events
            .contains(&IntroCutEvent::InstallationRefused(IntroRoom::Fight))
    );
    assert!(
        taken
            .events
            .contains(&IntroCutEvent::RoomRefused(IntroRoom::Fight))
    );
    assert!(!taken.events.iter().any(|event| matches!(
        event,
        IntroCutEvent::Installed(_) | IntroCutEvent::RoomTurned(_) | IntroCutEvent::Published(_)
    )));
}

#[test]
fn a_mixed_case_is_refused() {
    let mixed: VectorFile = toml::from_str(
        r#"
        vector = []
        [[timing_vector]]
        id = "mixed"
        source = "constructed"
        entries = []
        initial = { next = "text" }
        cuts = [{ offer = [true, true, true], expect = { draw = 1 } }]
        entry = { binding = "Jump", durable_energy = 44, language = "English" }
        expected_entry = { binding = "Jump", durable_energy = 44 }
        "#,
    )
    .expect("the mixed case reads");
    assert!(mixed.timing_vector[0].case().is_err());
}

/// C-uninterrupted's start on one cut with every permission, against an owner that accepts the
/// fight's installation and plays or refuses its turn as `turns` says.
fn fight_turn_on_one_cut(turns: Installation) -> (Timing, Room, Vec<Event>) {
    let vectors = timing_vectors();
    let start = vectors
        .iter()
        .find(|vector| vector.id == "C-uninterrupted")
        .expect("the file holds C-uninterrupted");
    let Ok(Case::Scene(initial, _)) = start.case() else {
        panic!("C-uninterrupted is a scene case");
    };
    let mut state = timing(initial);
    let mut room = Room {
        sounds: Vec::new(),
        art: UNNAMED_ART,
        answer: Installation::Accepted,
        installed: None,
        calls: Vec::new(),
        untimely: Vec::new(),
        turns,
        heard: Vec::new(),
    };
    let content = content();
    let cut = IntroCut {
        permissions: permissions([true; 3]),
        pressed: AdvancePress::Any,
        music: music(MusicWaiting::from(false)),
        frame_count: Parity::Even,
    };
    let script = ScriptContext {
        content: &content,
        rules: Rules::REFERENCE,
    };
    let events = take_cut(&mut state, &cut, script, &mut room);
    (state, room, events)
}

// Spec: IntroRoomAdvances, VisibleFightTurn. The fight's first turn answers the stage step that
// started it: on the cut it is taken, it hears the scene's dissolve and the stage's request.
#[test]
fn the_room_turn_hears_its_stage_step() {
    let (state, room, _) = fight_turn_on_one_cut(Installation::Accepted);
    let [(dissolve, requests)] = room.heard.as_slice() else {
        panic!("one turn was taken: {:?}", room.heard);
    };
    assert_eq!(*dissolve, state.scene.dissolve);
    assert!(
        requests.contains(&IntroEvent::Flashback(
            scenes::intro::FlashbackRequest::StartZebesFight
        )),
        "{requests:?}"
    );
}

// Spec: IntroRoomAdvances. An owner that refuses the turn leaves the frame waiting for its
// room: nothing is turned or published, and the held stage step is the one the turn heard.
#[test]
fn a_refused_turn_keeps_the_frame_waiting() {
    let (state, room, events) = fight_turn_on_one_cut(Installation::Refused);
    assert!(events.contains(&IntroCutEvent::RoomRefused(IntroRoom::Fight)));
    assert!(!events.iter().any(|event| matches!(
        event,
        IntroCutEvent::RoomTurned(_) | IntroCutEvent::Published(_)
    )));
    let IntroWork::AwaitingRoom {
        room: needed,
        frame,
    } = &state.work
    else {
        panic!("the frame still waits for its room");
    };
    assert_eq!(*needed, IntroRoom::Fight);
    assert_eq!(room.heard[0].1, frame.stage_step.events);
}
