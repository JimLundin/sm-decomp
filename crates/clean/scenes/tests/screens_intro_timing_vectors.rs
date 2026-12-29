#![cfg(test)]

use core::fmt::{self, Debug};
use core::num::Wrapping;

use enum_map::EnumMap;
use render::Palette;
use render::light::{FadeCount, Level, ScreenLight};
use save_files::{Gear, NO_PLAY_TIME, PlayerProfile, RetainedWords, Stored, UnnamedParts};
use scenes::intro::state::{
    CaretScript, ClickTurn, FadingColours, FightHide, FightVisibility, Glows, IntroRoom,
    IntroStage, IntroState, PageScript, Pan, RoomTurnCheckpoint, ScriptPlace, StageWait, TextPlace,
};
use scenes::intro::{
    AdvancePress, CutPermissions, DissolveSets, EncounterReplies, HandOn, HeldFrame, Installation,
    IntroContent, IntroCut, IntroCutEvent, IntroEntered, IntroEvent, IntroInstallation,
    IntroReport, IntroRoomContext, IntroRoomPlay, IntroRoomTurn, IntroRoomTurned, IntroSample,
    IntroTiming, IntroWork, LENT_EQUIPMENT, Language, Letter, Offer, PreparedFrame, Publication,
    RoomContributions, RoomPicture, Rules, SamusTurn, Script, ScriptContext, Shows, Step, enter,
    take_cut,
};
use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};
use sound::{CueId, EffectOffer, MusicHeard, MusicReply, MusicRequest, MusicWaiting};
use types::options::Settings;
use types::program::{Frames, Program};
use types::save_files::{Binding, Control, default_controls};
use types::supplies::Stock;
use types::{ControllerButton, Pair, Parity, Set};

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

enum Case<'v> {
    Entry(&'v EntryPart, &'v ExpectedEntry),
    Scene(&'v Initial, &'v [CutPart]),
}

impl TimingVector {
    fn scene_initial(&self) -> Option<&Initial> {
        match self.case() {
            Ok(Case::Scene(initial, _)) => Some(initial),
            Ok(Case::Entry(..)) | Err(_) => None,
        }
    }

    fn case(&self) -> Result<Case<'_>, String> {
        let refused = |why: &str| Err(format!("{}: {why}", self.id));
        match (
            &self.entry,
            &self.expected_entry,
            &self.initial,
            self.cuts.as_deref(),
        ) {
            (Some(opening), Some(expected), None, None) => Ok(Case::Entry(opening, expected)),
            (None, None, Some(initial), Some(cuts))
                if !cuts.is_empty() && cuts.iter().all(|cut| cut.expect != Expect::default()) =>
            {
                Ok(Case::Scene(initial, cuts))
            }
            (Some(_), _, None, None) | (_, Some(_), None, None) => {
                refused("an entry case supplies entry and expected_entry")
            }
            (None, None, Some(_), _) | (None, None, _, Some(_)) => {
                refused("a scene case has an initial state and cuts that each assert")
            }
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
    waiting: Option<WaitingForSamus>,
    dark: Option<OpeningPicture>,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum WaitingForSamus {
    Waiting,
    Created,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum OpeningPicture {
    Dark,
    Visible,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum Checkpoint {
    Restore,
    Keep,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum RoomRefusal {
    Refused,
    NoRefusal,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum EquipmentLoan {
    Lent,
    Unchanged,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum TextClear {
    Cleared,
    Kept,
}

impl TextClear {
    fn observed(report: &IntroReport) -> Self {
        if report.events.contains(&IntroEvent::TextCleared) {
            Self::Cleared
        } else {
            Self::Kept
        }
    }
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum WorkCompletion {
    Completed,
    Pending,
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
    #[serde(rename = "opening_setup")]
    OpeningSetup,
    Scene,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Initial {
    next: Work,
    pad: Option<AdvancePress>,
    #[serde(rename = "stage_sounds")]
    _stage_sounds: Option<Vec<String>>,
    room_sounds: Option<Vec<String>>,
    text_sounds: Option<Vec<String>>,
    installed: Option<String>,
    prior_picture: Option<PictureRecord>,
    next_picture: Option<PictureRecord>,
    pending: Option<Pending>,
    stage: Option<IntroStage>,
    level: Option<Level>,
    fade: Option<FadeCount>,
    track_waits: Option<MusicWaiting>,
    fight: Option<FightVisibility>,
    prior_parity: Option<Parity>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CutPart {
    offer: CutOffers,
    scene_work_end: Option<Offer>,
    restore: Option<Checkpoint>,
    pad: Option<AdvancePress>,
    track_waits: Option<MusicWaiting>,
    next_picture: Option<PictureRecord>,
    expect: Expect,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct CutOffers {
    new_work: Offer,
    room_advance: Offer,
    publication: Offer,
}

impl CutOffers {
    const fn with_end(self, scene_work_end: Offer) -> CutPermissions {
        CutPermissions {
            new_work: self.new_work,
            room_advance: self.room_advance,
            publication: self.publication,
            scene_work_end,
        }
    }
}

#[derive(Deserialize, Default, PartialEq)]
#[serde(deny_unknown_fields)]
struct Expect {
    draw: Option<usize>,
    install: Option<String>,
    turn: Option<usize>,
    publish: Option<usize>,
    publication: Option<Publication>,
    work_completed: Option<WorkCompletion>,
    music: Option<Vec<MusicRequest>>,
    sample: Option<AdvancePress>,
    order: Option<Vec<String>>,
    sounds: Option<Vec<String>>,
    pending: Option<Pending>,
    shown: Option<PictureRecord>,
    refused: Option<RoomRefusal>,
    loan: Option<EquipmentLoan>,
    actor: Option<usize>,
    weapons: Option<usize>,
    health: Option<usize>,
    actor_picture: Option<ActorPicture>,
    parity: Option<Parity>,
}

#[derive(Deserialize, Clone, Copy, Debug, Default, PartialEq)]
#[serde(deny_unknown_fields)]
struct PictureRecord {
    colour: Option<u16>,
    sprite: Option<u16>,
    page: Option<u8>,
    text_cleared: Option<TextClear>,
    stage: Option<IntroStage>,
    fade: Option<u16>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
struct EncounterArt {
    colour: u16,
    sprite: u16,
}

impl EncounterArt {
    fn of(record: Option<PictureRecord>) -> Option<Self> {
        let loaded = record?;
        Some(Self {
            colour: loaded.colour?,
            sprite: loaded.sprite?,
        })
    }
}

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Call {
    Install(IntroInstallation),
    Turn(IntroRoom),
}

impl Call {
    const fn observation(self) -> RoomCall {
        match self {
            Self::Install(request) => RoomCall::Install(request.room()),
            Self::Turn(room) => RoomCall::Turn(room),
        }
    }
}

#[derive(PartialEq, Eq)]
enum RoomCall {
    Install(IntroRoom),
    Turn(IntroRoom),
}

impl RoomCall {
    fn name(&self) -> String {
        match self {
            Self::Install(_) => "install",
            Self::Turn(_) => "turn",
        }
        .to_owned()
    }
}

impl Debug for RoomCall {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (Self::Install(room) | Self::Turn(room)) = self;
        f.debug_tuple("").field(&self.name()).field(room).finish()
    }
}

struct RoomSound {
    offer: EffectOffer,
    name: String,
}

#[derive(Debug)]
struct HeardStageStep {
    dissolve: u16,
    events: Vec<IntroEvent>,
}

struct Room {
    sounds: Vec<RoomSound>,
    art: EncounterArt,
    answer: Installation,
    installed: Option<IntroRoom>,
    calls: Vec<Call>,
    untimely: Vec<Call>,
    turns: Installation,
    heard: Vec<HeardStageStep>,
}

impl Room {
    const fn empty() -> Self {
        Self {
            sounds: Vec::new(),
            art: UNNAMED_ART,
            answer: Installation::Accepted,
            installed: None,
            calls: Vec::new(),
            untimely: Vec::new(),
            turns: Installation::Accepted,
            heard: Vec::new(),
        }
    }

    const fn show_art(&mut self, art: EncounterArt) {
        self.art = art;
    }
}

const fn turned_room(turn: IntroRoomTurn) -> IntroRoom {
    match turn {
        IntroRoomTurn::Fight { .. } => IntroRoom::Fight,
        IntroRoomTurn::Discovery => IntroRoom::Discovery,
    }
}

impl IntroRoomPlay for Room {
    type Picture = Drawn;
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
        self.heard.push(HeardStageStep {
            dissolve: context.scene.dissolve,
            events: context.report.events.clone(),
        });
        if self.turns == Installation::Refused {
            Err(turned_room(turn))
        } else {
            Ok(IntroRoomTurned {
                replies: EncounterReplies::QUIET,
                sounds: self.sounds.iter().map(|sound| sound.offer).collect(),
                picture: RoomContributions {
                    encounter: Drawn::Encounter(self.art),
                    samus: Drawn::Samus,
                    shots: Drawn::Shots,
                },
            })
        }
    }
}

impl RoomSound {
    fn authored(name: &str) -> Self {
        let known = match name {
            "actor" => Some(CueId::SpinEnded),
            "encounter" => Some(CueId::ScrewAttackEnded),
            _ => None,
        };
        assert_ne!(known, None, "unknown room offer {name}");
        let cue = known.expect("unknown room offer");
        Self {
            offer: EffectOffer::usual(cue),
            name: name.to_owned(),
        }
    }
}

fn room_sounds(names: &[String]) -> Vec<RoomSound> {
    names
        .iter()
        .map(String::as_str)
        .map(RoomSound::authored)
        .collect()
}

fn long_show(shows: Shows) -> Step {
    Step::Show {
        shows,
        hold: Frames::new(LONG_HOLD).unwrap(),
    }
}

fn held_script<Key>(_: Key) -> Script {
    Program(Vec::from([long_show(Shows::Nothing)]))
}

fn authored_page(page: PageScript) -> Script {
    match page {
        PageScript::One => Program(Vec::from([long_show(Shows::Text(Letter {
            glyph: PAGE_LETTER,
            at: TextPlace { column: 2, row: 3 },
        }))])),
        PageScript::Two
        | PageScript::Three
        | PageScript::Four
        | PageScript::Five
        | PageScript::Six => held_script(page),
    }
}

fn content() -> IntroContent {
    IntroContent {
        pages: EnumMap::from_fn(authored_page),
        eyes: EnumMap::from_fn(held_script),
        baby: EnumMap::from_fn(held_script),
        caret: EnumMap::from_fn(held_script),
        full: Palette::BLACK,
        sets: EnumMap::from_array(std::array::repeat(DissolveSets {
            dims: Vec::new(),
            brightens: Vec::new(),
        })),
        text: Vec::new(),
        caret_colours: Vec::new(),
        caret_home: Pair {
            x: Wrapping(8),
            y: Wrapping(16),
        },
    }
}

struct WorkStart {
    stage: IntroStage,
    dissolve: u16,
    pressed: AdvancePress,
}

impl WorkStart {
    const fn new(stage: IntroStage, dissolve: u16, pressed: AdvancePress) -> Self {
        Self {
            stage,
            dissolve,
            pressed,
        }
    }
}

impl Work {
    const fn start(self) -> WorkStart {
        match self {
            Self::Opening => WorkStart::new(IntroStage::Begins, 0, AdvancePress::None),
            Self::FightStart => WorkStart::new(IntroStage::PageOneWaits, 0, AdvancePress::Any),
            Self::Fight => WorkStart::new(IntroStage::Fight, u16::MAX, AdvancePress::None),
            Self::FightHide => WorkStart::new(IntroStage::OutOfFight, 1, AdvancePress::None),
            Self::Text => WorkStart::new(IntroStage::Text, u16::MAX, AdvancePress::None),
            Self::DiscoveryStart => {
                WorkStart::new(IntroStage::PageTwoWaits, u16::MAX, AdvancePress::Any)
            }
            Self::Discovery => WorkStart::new(IntroStage::Discovery, u16::MAX, AdvancePress::None),
        }
    }
}

fn scene(initial: &Initial, start: &WorkStart) -> IntroState {
    let &WorkStart {
        stage, dissolve, ..
    } = start;
    let page = match (
        initial.prior_picture.and_then(|p| p.page),
        &initial.text_sounds,
    ) {
        (_, Some(_)) => Some(ScriptPlace::start(PageScript::One)),
        (Some(page), None) => Some(ScriptPlace::start(page_script(page))),
        (None, None) => None,
    };
    let brightness = ScreenLight::Lit(initial.level.unwrap_or(Level::FULL));
    IntroState {
        stage: initial.stage.unwrap_or(stage),
        wait: StageWait::ZERO,
        colours: FadingColours::still_black(),
        dissolve,
        pan: Pan::AT_REST,
        height: 0,
        fight: initial.fight.unwrap_or(FightVisibility::InFront),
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
        brightness,
        fade: initial.fade.unwrap_or(FadeCount::ZERO),
    }
}

fn page_script(page: u8) -> PageScript {
    let found = match page {
        1 => Some(PageScript::One),
        2 => Some(PageScript::Two),
        3 => Some(PageScript::Three),
        4 => Some(PageScript::Four),
        5 => Some(PageScript::Five),
        6 => Some(PageScript::Six),
        _ => None,
    };
    assert_ne!(found, None, "no page {page}");
    found.expect("no page")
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

fn room_lookup(name: &str) -> Result<Option<IntroRoom>, &str> {
    match name {
        "" => Ok(None),
        "fight" => Ok(Some(IntroRoom::Fight)),
        "discovery" => Ok(Some(IntroRoom::Discovery)),
        other => Err(other),
    }
}

fn room_named(name: &str) -> Option<IntroRoom> {
    let found = room_lookup(name);
    assert_eq!(found.err(), None, "no room {name}");
    found.expect("no room")
}

fn room_name(room: IntroRoom) -> String {
    match room {
        IntroRoom::Fight => "fight",
        IntroRoom::Discovery => "discovery",
    }
    .to_owned()
}

const UNNAMED_ART: EncounterArt = EncounterArt {
    colour: 0,
    sprite: 0,
};

fn opening_colour(initial: &Initial) -> Option<u16> {
    match initial.next {
        Work::Opening => initial.next_picture.and_then(|p| p.colour),
        Work::FightStart
        | Work::Fight
        | Work::FightHide
        | Work::Text
        | Work::DiscoveryStart
        | Work::Discovery => None,
    }
}

fn scene_work(initial: &Initial, scene: &mut IntroState, sample: IntroSample) -> IntroWork<Drawn> {
    let content = content();
    let frame = scenes::intro::begin_frame(
        scene,
        sample.pressed,
        &sample.music,
        ScriptContext {
            content: &content,
            rules: Rules::REFERENCE,
        },
    )
    .hold();
    IntroWork::AwaitingSceneEnd {
        kind: if initial.pending == Some(Pending::OpeningSetup) {
            scenes::intro::SceneWorkKind::OpeningSetup
        } else {
            scenes::intro::SceneWorkKind::SceneOnly
        },
        frame: Box::new(frame),
        sample,
    }
}

fn light_opening(scene: &mut IntroState, initial: &Initial) {
    if let Some(colour) = opening_colour(initial) {
        let fade = scene.colours.colour_mut(0);
        *fade = scenes::intro::state::FadingColour {
            red: fade.red.with_level(colour),
            green: fade.green.with_level(0),
            blue: fade.blue.with_level(0),
        };
    }
}

fn timing(initial: &Initial) -> IntroTiming<Drawn> {
    let start = initial.next.start();
    let default_pad = start.pressed;
    let mut scene = scene(initial, &start);
    let sample = IntroSample {
        pressed: initial.pad.unwrap_or(default_pad),
        music: music(initial.track_waits.unwrap_or(MusicWaiting::Ready)),
    };
    light_opening(&mut scene, initial);
    let work = match initial.pending.unwrap_or(Pending::Nothing) {
        Pending::Nothing => IntroWork::AtRest,
        Pending::Room => IntroWork::AwaitingRoom {
            room: scene.stage.room().expect("pending room work names a room"),
            sample,
            frame: Box::new(HeldFrame {
                stage_step: IntroReport::empty(),
                turn: RoomTurnCheckpoint {
                    hide: FightHide::NotAsked,
                },
            }),
        },
        Pending::Picture => IntroWork::AwaitingPublication(Box::new(PreparedFrame {
            scene: scene.clone(),
            sample,
            report: IntroReport::empty(),
            room: EncounterArt::of(initial.next_picture).map(every_contribution),
        })),
        Pending::OpeningSetup | Pending::Scene => scene_work(initial, &mut scene, sample),
    };
    IntroTiming {
        scene,
        room: initial.installed.as_deref().and_then(room_named),
        work,
    }
}

const fn music(waiting: MusicWaiting) -> MusicReply {
    MusicReply {
        waiting,
        set: None,
        track: MusicHeard::Silence,
    }
}

enum Shown {
    Prior(PictureRecord),
    Published(Box<PreparedFrame<Drawn>>),
}

impl Shown {
    fn record(&self) -> PictureRecord {
        match self {
            &Self::Prior(record) => record,
            Self::Published(frame) => {
                let art = frame.room.as_ref().and_then(art_of);
                PictureRecord {
                    colour: art
                        .map(|room_art| room_art.colour)
                        .or_else(|| opening_marker(frame)),
                    sprite: art.map(|room_art| room_art.sprite),
                    page: frame.scene.page.map(|page| page_number(page.script)),
                    text_cleared: Some(TextClear::observed(&frame.report)),
                    stage: Some(frame.scene.stage),
                    fade: Some(frame.scene.fade.get()),
                }
            }
        }
    }
}

fn opening_marker(frame: &PreparedFrame<Drawn>) -> Option<u16> {
    let FadingColours(colours) = &frame.scene.colours;
    if frame.scene.stage == IntroStage::OpeningLoads {
        Some(colours[0].red.level())
    } else {
        None
    }
}

struct Failures {
    id: String,
    found: Vec<String>,
}

impl Failures {
    fn check<T: PartialEq + Debug>(&mut self, what: &str, expected: Option<T>, actual: &T) {
        if let Some(wanted) = expected.filter(|wanted| wanted != actual) {
            self.found.push(format!(
                "{} {what}: expected {wanted:?}, got {actual:?}",
                self.id
            ));
        }
    }
}

fn check_shown(failures: &mut Failures, expected: Option<PictureRecord>, shown: &Shown) {
    if let Some(wanted) = expected {
        let actual = shown.record();
        failures.check("shown colour", wanted.colour.map(Some), &actual.colour);
        failures.check("shown sprite", wanted.sprite.map(Some), &actual.sprite);
        failures.check("shown page", wanted.page.map(Some), &actual.page);
        failures.check(
            "shown text cleared",
            wanted.text_cleared,
            &actual.text_cleared.unwrap_or(TextClear::Kept),
        );
        failures.check("shown stage", wanted.stage.map(Some), &actual.stage);
        failures.check("shown fade", wanted.fade.map(Some), &actual.fade);
    }
}

fn has_samus_play(event: &IntroCutEvent<Drawn>) -> bool {
    matches!(
        event,
        IntroCutEvent::RoomTurned(IntroRoomTurn::Fight {
            samus: SamusTurn::Plays,
            ..
        })
    )
}

fn order_name(event: &IntroCutEvent<Drawn>) -> Option<String> {
    match event {
        IntroCutEvent::Sampled { .. } => Some("sample".to_owned()),
        IntroCutEvent::DrawAsked => Some("draw".to_owned()),
        IntroCutEvent::Installed(_) => Some("install".to_owned()),
        IntroCutEvent::RoomTurned(_) => Some("turn".to_owned()),
        IntroCutEvent::Published(_) => Some("publish".to_owned()),
        IntroCutEvent::Scene(_)
        | IntroCutEvent::Music(_)
        | IntroCutEvent::InstallationRefused(_)
        | IntroCutEvent::RoomRefused(_)
        | IntroCutEvent::RoomSound(_)
        | IntroCutEvent::WorkCompleted => None,
    }
}

fn sound_name(event: &IntroCutEvent<Drawn>, room: &Room) -> Option<String> {
    match event {
        IntroCutEvent::Music(_) => Some("music".to_owned()),
        &IntroCutEvent::Scene(IntroEvent::Effect(offer)) => {
            assert_eq!(offer, EffectOffer::usual(CueId::IntroClick));
            Some("click".to_owned())
        }
        &IntroCutEvent::RoomSound(sound) => {
            let named = room
                .sounds
                .iter()
                .find(|named| named.offer == sound)
                .expect("the room supplied this offer");
            Some(named.name.clone())
        }
        IntroCutEvent::Sampled { .. }
        | IntroCutEvent::DrawAsked
        | IntroCutEvent::Scene(_)
        | IntroCutEvent::Installed(_)
        | IntroCutEvent::InstallationRefused(_)
        | IntroCutEvent::RoomRefused(_)
        | IntroCutEvent::RoomTurned(_)
        | IntroCutEvent::WorkCompleted
        | IntroCutEvent::Published(_) => None,
    }
}

const fn call_reported(event: &IntroCutEvent<Drawn>) -> Option<RoomCall> {
    match event {
        &IntroCutEvent::Installed(room) | &IntroCutEvent::InstallationRefused(room) => {
            Some(RoomCall::Install(room))
        }
        &IntroCutEvent::RoomTurned(turn) => Some(RoomCall::Turn(turned_room(turn))),
        IntroCutEvent::Sampled { .. }
        | IntroCutEvent::DrawAsked
        | IntroCutEvent::Scene(_)
        | IntroCutEvent::Music(_)
        | IntroCutEvent::RoomRefused(_)
        | IntroCutEvent::RoomSound(_)
        | IntroCutEvent::WorkCompleted
        | IntroCutEvent::Published(_) => None,
    }
}

const fn pending<Picture>(work: &IntroWork<Picture>) -> Pending {
    match work {
        IntroWork::AtRest => Pending::Nothing,
        IntroWork::AwaitingSceneEnd {
            kind: scenes::intro::SceneWorkKind::OpeningSetup,
            ..
        } => Pending::OpeningSetup,
        IntroWork::AwaitingSceneEnd {
            kind: scenes::intro::SceneWorkKind::SceneOnly,
            ..
        } => Pending::Scene,
        IntroWork::AwaitingRoom { .. } => Pending::Room,
        IntroWork::AwaitingPublication(_) => Pending::Picture,
    }
}

fn restored(state: &IntroTiming<Drawn>, failures: &mut Failures) -> IntroTiming<Drawn> {
    let saved = toml::to_string(state).expect("the timing saves");
    let loaded: IntroTiming<Drawn> = toml::from_str(&saved).expect("the saved timing reads");
    failures.check("restored timing", Some(state.clone()), &loaded);
    loaded
}

struct Run {
    state: IntroTiming<Drawn>,
    room: Room,
    pad: AdvancePress,
    track_waits: MusicWaiting,
    frame_count: Parity,
    sample: Option<AdvancePress>,
    shown: Shown,
}

struct CutTaken {
    events: Vec<IntroCutEvent<Drawn>>,
    calls: Vec<Call>,
}

impl Run {
    fn from_initial(initial: &Initial, answer: Installation) -> Self {
        let installed = initial.installed.as_deref().and_then(room_named);
        let default_pad = initial.next.start().pressed;
        Self {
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
            track_waits: initial.track_waits.unwrap_or(MusicWaiting::Ready),
            frame_count: initial.prior_parity.unwrap_or(Parity::Even),
            sample: None,
            shown: Shown::Prior(initial.prior_picture.unwrap_or_default()),
        }
    }

    fn apply(
        &mut self,
        cut: &CutPart,
        script: ScriptContext<'_>,
        failures: &mut Failures,
    ) -> CutTaken {
        if cut.restore == Some(Checkpoint::Restore) {
            self.state = restored(&self.state, failures);
        }
        self.pad = match cut.pad {
            Some(pad) => pad,
            None => self.pad,
        };
        self.track_waits = match cut.track_waits {
            Some(waits) => waits,
            None => self.track_waits,
        };
        if let Some(next) = EncounterArt::of(cut.next_picture) {
            self.room.show_art(next);
        }
        let offered = IntroCut {
            permissions: cut
                .offer
                .with_end(cut.scene_work_end.unwrap_or(Offer::Withheld)),
            pressed: self.pad,
            music: music(self.track_waits),
            frame_count: self.frame_count,
        };
        let taken = CutTaken {
            events: take_cut(&mut self.state, &offered, script, &mut self.room),
            calls: core::mem::take(&mut self.room.calls),
        };
        taken.check_calls(failures, &cut.expect);
        check_cut(failures, &cut.expect, &taken.events, self);
        taken
    }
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
    let mut run = Run::from_initial(initial, answer);
    let taken = cuts
        .iter()
        .map(|cut| run.apply(cut, script, failures))
        .collect();
    failures.check("untimely room calls", Some(Vec::new()), &run.room.untimely);
    taken
}

fn room_call_names(order: &[String]) -> Vec<String> {
    order
        .iter()
        .filter(|name| matches!(name.as_str(), "install" | "turn"))
        .cloned()
        .collect()
}

impl CutTaken {
    fn check_calls(&self, failures: &mut Failures, expect: &Expect) {
        let reported: Vec<RoomCall> = self.events.iter().filter_map(call_reported).collect();
        let received: Vec<RoomCall> = self.calls.iter().copied().map(Call::observation).collect();
        failures.check("calls reported", Some(received), &reported);
        let names: Vec<String> = self
            .calls
            .iter()
            .map(|call| call.observation().name())
            .collect();
        let stated = expect.order.as_deref().map(room_call_names);
        failures.check("room call order", stated, &names);
        let installs: Vec<String> = self
            .calls
            .iter()
            .filter_map(|call| match call {
                Call::Install(request) => Some(room_name(request.room())),
                Call::Turn(_) => None,
            })
            .collect();
        failures.check("room installs", expect.install.clone(), &installs.concat());
        let turns = self
            .calls
            .iter()
            .filter(|call| matches!(call, Call::Turn(_)))
            .count();
        failures.check("room turns", expect.turn, &turns);
    }
}

fn installed_name(event: &IntroCutEvent<Drawn>) -> Option<String> {
    let &IntroCutEvent::Installed(room) = event else {
        return None;
    };
    Some(room_name(room))
}

fn music_request(event: &IntroCutEvent<Drawn>) -> Option<MusicRequest> {
    let IntroCutEvent::Music(request) = event else {
        return None;
    };
    Some(request.clone())
}

impl Run {
    fn note(&mut self, event: &IntroCutEvent<Drawn>) {
        if let &IntroCutEvent::Sampled { pressed, .. } = event {
            self.sample = Some(pressed);
        }
        if let IntroCutEvent::Published(frame) = event {
            self.shown = Shown::Published(frame.clone());
        }
    }
}

fn work_completion(events: &[IntroCutEvent<Drawn>]) -> WorkCompletion {
    if events.contains(&IntroCutEvent::WorkCompleted) {
        WorkCompletion::Completed
    } else {
        WorkCompletion::Pending
    }
}

fn check_cut(
    failures: &mut Failures,
    expect: &Expect,
    events: &[IntroCutEvent<Drawn>],
    run: &mut Run,
) {
    for event in events {
        run.note(event);
    }
    let draws = events
        .iter()
        .filter(|e| matches!(e, IntroCutEvent::DrawAsked))
        .count();
    failures.check("draws", expect.draw, &draws);
    let installed: Vec<String> = events.iter().filter_map(installed_name).collect();
    failures.check("install", expect.install.clone(), &installed.concat());
    let turns = events
        .iter()
        .filter(|e| matches!(e, IntroCutEvent::RoomTurned(_)))
        .count();
    failures.check("turns", expect.turn, &turns);
    let published = events
        .iter()
        .filter(|e| matches!(e, IntroCutEvent::Published(_)))
        .count();
    failures.check("publications", expect.publish, &published);
    let publication = if published == 0 {
        run.state.publication()
    } else {
        Publication::Published
    };
    failures.check("publication status", expect.publication, &publication);
    check_outputs(failures, expect, events, run);
    check_room_events(failures, expect, events);
    check_fight(failures, expect, events, run);
}

fn check_outputs(
    failures: &mut Failures,
    expect: &Expect,
    events: &[IntroCutEvent<Drawn>],
    run: &Run,
) {
    failures.check(
        "work completed",
        expect.work_completed,
        &work_completion(events),
    );
    let music: Vec<MusicRequest> = events.iter().filter_map(music_request).collect();
    failures.check("music offers", expect.music.clone(), &music);
    failures.check("sample", expect.sample.map(Some), &run.sample);
    let order: Vec<String> = events.iter().filter_map(order_name).collect();
    failures.check("order", expect.order.clone(), &order);
    let sounds: Vec<String> = events
        .iter()
        .filter_map(|event| sound_name(event, &run.room))
        .collect();
    failures.check("sounds", expect.sounds.clone(), &sounds);
    failures.check("pending", expect.pending, &pending(&run.state.work));
    check_shown(failures, expect.shown, &run.shown);
}

fn check_room_events(failures: &mut Failures, expect: &Expect, events: &[IntroCutEvent<Drawn>]) {
    let refusal = if events
        .iter()
        .any(|event| matches!(event, IntroCutEvent::RoomRefused(_)))
    {
        RoomRefusal::Refused
    } else {
        RoomRefusal::NoRefusal
    };
    failures.check("refused", expect.refused, &refusal);
    let lent = IntroCutEvent::Scene(IntroEvent::EquipmentSet(LENT_EQUIPMENT));
    let loan = if events.contains(&lent) {
        EquipmentLoan::Lent
    } else {
        EquipmentLoan::Unchanged
    };
    failures.check("loan", expect.loan, &loan);
    let plays = events.iter().filter(|e| has_samus_play(e)).count();
    failures.check("actor turns", expect.actor, &plays);
    failures.check("weapon turns", expect.weapons, &plays);
    failures.check("health ticks", expect.health, &plays);
}

fn fight_encounter(event: &IntroCutEvent<Drawn>) -> Option<Parity> {
    let &IntroCutEvent::RoomTurned(IntroRoomTurn::Fight { encounter, .. }) = event else {
        return None;
    };
    Some(encounter)
}

fn check_fight(
    failures: &mut Failures,
    expect: &Expect,
    events: &[IntroCutEvent<Drawn>],
    run: &Run,
) {
    let parity = events.iter().find_map(fight_encounter);
    failures.check("encounter parity", expect.parity.map(Some), &parity);
    if let Some(expected) = expect.actor_picture {
        check_actor_picture(failures, run, expected);
    }
}

fn check_actor_picture(failures: &mut Failures, run: &Run, expected: ActorPicture) {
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

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum ActorPicture {
    Shown,
    Suppressed,
}

impl ActorPicture {
    const fn holds(self, part: Drawn) -> Option<Drawn> {
        match self {
            Self::Shown => Some(part),
            Self::Suppressed => None,
        }
    }
}

fn check_contributions(
    failures: &mut Failures,
    which: &str,
    expected: ActorPicture,
    frame: &PreparedFrame<Drawn>,
) {
    match &frame.room {
        None => failures.found.push(format!(
            "{} {which}: the frame has no room picture",
            failures.id
        )),
        Some(picture) => check_room_picture(failures, which, expected, picture),
    }
}

fn check_room_picture(
    failures: &mut Failures,
    which: &str,
    expected: ActorPicture,
    picture: &RoomPicture<Drawn>,
) {
    let samus = expected.holds(Drawn::Samus);
    failures.check(&format!("{which} samus"), Some(samus), &picture.samus);
    let shots = expected.holds(Drawn::Shots);
    failures.check(&format!("{which} shots"), Some(shots), &picture.shots);
    failures.check(
        &format!("{which} encounter kept"),
        Some(1),
        &art_of(picture).iter().len(),
    );
}

fn profile(entry: &EntryPart) -> PlayerProfile {
    let no_gear = Gear {
        items: Set::default(),
        beams: Set::default(),
        unnamed: UnnamedParts::NONE,
    };
    let authored_binding = |control, binding| {
        if control == entry.binding {
            REBOUND
        } else {
            binding
        }
    };
    let controls = default_controls().map(authored_binding);
    PlayerProfile {
        owned: no_gear,
        in_use: no_gear,
        controls,
        directions: EnumMap::from_array(std::array::repeat(REBOUND)),
        settings: Settings::default(),
        energy: Stock {
            count: entry.durable_energy,
            capacity: entry.durable_energy,
        },
        reserves: Stock::EMPTY,
        reserve_mode: Stored::Known(types::supplies::ReserveMode::NoTank),
        spare_supply_word: 0,
        ammunition: EnumMap::default(),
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
    match enter::<()>(&hand_on) {
        Ok(entered) => check_entered(failures, expected, entered),
        Err(_) => failures
            .found
            .push(format!("{}: the entry is refused", failures.id)),
    }
}

fn check_entered(
    failures: &mut Failures,
    expected: &ExpectedEntry,
    IntroEntered { timing, samus }: IntroEntered<()>,
) {
    failures.check("binding", Some(REBOUND), &samus.controls[expected.binding]);
    let waiting = match samus.samus {
        player::intro_entry::state::Presence::Waiting { energy } => Some(energy),
        player::intro_entry::state::Presence::Created { .. } => None,
    };
    let presence = match waiting {
        Some(_) => WaitingForSamus::Waiting,
        None => WaitingForSamus::Created,
    };
    failures.check("waiting", expected.waiting, &presence);
    failures.check(
        "durable energy",
        Some(Some(expected.durable_energy)),
        &waiting,
    );
    let picture = if timing.scene.brightness == ScreenLight::BLACK
        && timing.scene.stage == IntroStage::Begins
    {
        OpeningPicture::Dark
    } else {
        OpeningPicture::Visible
    };
    failures.check("dark", expected.dark, &picture);
    failures.check("work", Some(Pending::Nothing), &pending(&timing.work));
}

fn run(vector: &TimingVector) -> Vec<String> {
    let mut failures = Failures {
        id: vector.id.clone(),
        found: Vec::new(),
    };
    match vector.case() {
        Ok(Case::Entry(entry, expected)) => check_entry(&mut failures, entry, expected),
        Ok(Case::Scene(initial, cuts)) => {
            let _ = run_cuts(initial, cuts, Installation::Accepted, &mut failures);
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
    assert_ne!(
        vectors
            .iter()
            .position(|vector| matches!(vector.case(), Ok(Case::Scene(..)))),
        None,
        "the file holds scene timing vectors"
    );
    let failures: Vec<String> = vectors.iter().flat_map(run).collect();
    assert_eq!(failures.len(), 0, "{}", failures.join("\n"));
}

fn bare_cut(offer: CutOffers) -> CutPart {
    CutPart {
        offer,
        scene_work_end: None,
        restore: None,
        pad: None,
        track_waits: None,
        next_picture: None,
        expect: Expect::default(),
    }
}

struct FightStart {
    taken: CutTaken,
    failures: Vec<String>,
}

fn observe_fight_start(answer: Installation) -> FightStart {
    let vectors = timing_vectors();
    let start = vectors
        .iter()
        .find(|vector| vector.id == "C-uninterrupted")
        .expect("the file holds C-uninterrupted");
    let initial = start
        .scene_initial()
        .expect("C-uninterrupted is a scene case");
    let mut failures = Failures {
        id: start.id.clone(),
        found: Vec::new(),
    };
    let mut taken = run_cuts(
        initial,
        &[bare_cut(CutOffers {
            new_work: Offer::Offered,
            room_advance: Offer::Offered,
            publication: Offer::Offered,
        })],
        answer,
        &mut failures,
    );
    FightStart {
        taken: taken.remove(0),
        failures: failures.found,
    }
}

#[test]
fn an_accepted_installation_precedes_the_turn_on_one_cut() {
    let FightStart { taken, failures } = observe_fight_start(Installation::Accepted);
    assert_eq!(failures.len(), 0, "{}", failures.join("\n"));
    assert_eq!(
        taken.calls,
        [
            Call::Install(IntroInstallation::Fight { height: 0 }),
            Call::Turn(IntroRoom::Fight)
        ]
    );
}

const PAGE_ONE_HEIGHT: i16 = 8;

#[test]
fn the_fight_starts_from_the_current_picture_height() {
    let start = FightTurn::from_vector(Installation::Accepted);
    let state = start.state;
    let scene = state.scene;
    let mut fight = FightTurn {
        state: IntroTiming {
            scene: IntroState {
                height: PAGE_ONE_HEIGHT,
                ..scene
            },
            ..state
        },
        ..start
    };
    fight.take_cut();
    let FightTurn { room, events, .. } = fight;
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
    let shown = events.iter().find_map(published_height);
    assert_eq!(shown, Some(PAGE_ONE_HEIGHT));
}

fn published_height(event: &IntroCutEvent<Drawn>) -> Option<i16> {
    let IntroCutEvent::Published(frame) = event else {
        return None;
    };
    Some(frame.scene.height)
}

#[test]
fn a_refused_installation_takes_no_turn_on_one_cut() {
    let FightStart { taken, failures } = observe_fight_start(Installation::Refused);
    assert_eq!(failures.len(), 0, "{}", failures.join("\n"));
    assert_eq!(
        taken.calls,
        [Call::Install(IntroInstallation::Fight { height: 0 })]
    );
    assert_ne!(
        taken
            .events
            .iter()
            .position(|seen| seen == &IntroCutEvent::InstallationRefused(IntroRoom::Fight)),
        None
    );
    assert_ne!(
        taken
            .events
            .iter()
            .position(|seen| seen == &IntroCutEvent::RoomRefused(IntroRoom::Fight)),
        None
    );
    assert_eq!(
        taken.events.iter().position(|event| matches!(
            event,
            IntroCutEvent::Installed(_)
                | IntroCutEvent::RoomTurned(_)
                | IntroCutEvent::Published(_)
        )),
        None
    );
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
        cuts = [{ offer = { new_work = "Offered", room_advance = "Offered", publication = "Offered" }, expect = { draw = 1 } }]
        entry = { binding = "Jump", durable_energy = 44, language = "English" }
        expected_entry = { binding = "Jump", durable_energy = 44 }
        "#,
    )
    .expect("the mixed case reads");
    let row = mixed.timing_vector.first().expect("a timing row");
    assert_ne!(row.case().err(), None);
}

struct FightTurn {
    state: IntroTiming<Drawn>,
    room: Room,
    events: Vec<IntroCutEvent<Drawn>>,
}

fn observe_fight_turn(turns: Installation) -> FightTurn {
    let mut fight = FightTurn::from_vector(turns);
    fight.take_cut();
    fight
}

impl FightTurn {
    fn from_vector(turns: Installation) -> Self {
        let vectors = timing_vectors();
        let start = vectors
            .iter()
            .find(|vector| vector.id == "C-uninterrupted")
            .expect("the file holds C-uninterrupted");
        let initial = start
            .scene_initial()
            .expect("C-uninterrupted is a scene case");
        Self {
            state: timing(initial),
            room: Room {
                turns,
                ..Room::empty()
            },
            events: Vec::new(),
        }
    }

    fn take_cut(&mut self) {
        let content = content();
        let cut = IntroCut {
            permissions: CutPermissions::ALL,
            pressed: AdvancePress::Any,
            music: music(MusicWaiting::Ready),
            frame_count: Parity::Even,
        };
        let script = ScriptContext {
            content: &content,
            rules: Rules::REFERENCE,
        };
        self.events = take_cut(&mut self.state, &cut, script, &mut self.room);
    }
}

#[test]
fn the_room_turn_hears_its_stage_step() {
    let FightTurn { state, room, .. } = observe_fight_turn(Installation::Accepted);
    assert_eq!(room.heard.len(), 1, "one turn was taken: {:?}", room.heard);
    let [
        HeardStageStep {
            dissolve,
            events: requests,
        },
    ] = room.heard.as_array().expect("one turn was taken");
    assert_eq!(dissolve, &state.scene.dissolve);
    assert_ne!(
        requests
            .iter()
            .position(|seen| seen
                == &IntroEvent::Flashback(scenes::intro::FlashbackRequest::StartZebesFight)),
        None,
        "{requests:?}"
    );
}

#[test]
fn a_refused_turn_keeps_the_frame_waiting() {
    let FightTurn {
        state,
        room,
        events,
    } = observe_fight_turn(Installation::Refused);
    assert_ne!(
        events
            .iter()
            .position(|seen| seen == &IntroCutEvent::RoomRefused(IntroRoom::Fight)),
        None
    );
    assert_eq!(
        events.iter().position(|event| matches!(
            event,
            IntroCutEvent::RoomTurned(_) | IntroCutEvent::Published(_)
        )),
        None
    );
    assert_eq!(
        state.work.awaited_room(),
        Some(IntroRoom::Fight),
        "the frame still waits for its room"
    );
    let frame = state
        .work
        .room_frame()
        .expect("the frame still waits for its room");
    let heard = room.heard.first().expect("a heard step");
    assert_eq!(heard.events, frame.stage_step.events);
}
