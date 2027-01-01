#![cfg(test)]

mod boundary;
mod fixture;
mod storage;

use core::fmt::Write;

use enum_map::EnumMap;
mod image;
use image::{
    BatteryImage, CheckPair, CompletionMark, EncodedRun, IMAGE_BYTES, ImageData, ImageSlot,
    PAYLOAD_WORDS, RETAINED_BYTES, RememberedSelection, RetainedBytes, RetainedCartridgeData,
    SPARE_WORDS,
};
use save_files::{
    Cartridge, CheckValue, Completion, Destination, Gear, MoveDirection, PendingAction,
    PlayerProfile, RetainedCheck, RunSnapshot, SaveFilesState, SlotRecord, StorageRules, Stored,
    StoredArea, StoredRun, UnnamedParts, WorkingRun,
};
#[derive(Clone, Copy, Deserialize, Debug, PartialEq, Eq)]
enum MenuInspection {
    Inspected,
    Uninspected,
}
use save_files::{
    ChoiceProgress, ChoiceStage, FileSelectFrame, FlightFrame, FrameOfWork, LiveRun, MenuReport,
    ReadOutcome, ReadReceipt, Refusal, SaveCut, SaveFiles, SaveWork, StartData, WriteStage,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use types::file_select::{LoadStep, Slot};
use types::options::{FileBegins, Language, Settings, SpecialSetting};
use types::save_files::{Binding, ExploredCells, OpaqueValue};
use types::supplies::ReserveMode;
use types::{Area, ControllerButton, StationId};
use vector_file::NonEmpty;

use fixture::{Fixture, mark_of};

const DEFAULT_MARK: MarkName = MarkName::Other;

#[derive(Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RunFields {
    energy: Option<u16>,
    capacity: Option<u16>,
    destination: Option<DestinationName>,
    area: Option<AreaName>,
    station: Option<u16>,
    kept_profile: Option<u16>,
    placement_disabled: Option<u16>,
    startup_word: Option<u16>,
    event: Option<u16>,
    boss: Option<u16>,
    item_count: Option<u16>,
    map: Option<u16>,
    tail: Option<u16>,
    directions: Option<Vec<String>>,
    reserve_mode: Option<ReserveModeName>,
    spare_supply_word: Option<u16>,
    unnamed_gear: Option<UnnamedGear>,
}

impl RunFields {
    fn working_profile(&self, profile: PlayerProfile) -> PlayerProfile {
        let directions = match &self.directions {
            Some(names) => {
                let buttons: Vec<Binding> = names.iter().map(|name| button_named(name)).collect();
                EnumMap::from_array(buttons.try_into().unwrap())
            }
            None => profile.directions,
        };
        let reserve_mode = match self.reserve_mode {
            Some(name) => reserve_mode_named(name),
            None => profile.reserve_mode,
        };
        let PlayerProfile {
            owned,
            in_use,
            spare_supply_word,
            ..
        } = profile;
        let default_gear = UnnamedGear {
            owned: owned.unnamed,
            in_use: in_use.unnamed,
        };
        let unnamed = self.unnamed_gear.unwrap_or(default_gear);
        PlayerProfile {
            directions,
            reserve_mode,
            spare_supply_word: self.spare_supply_word.unwrap_or(spare_supply_word),
            owned: Gear {
                unnamed: unnamed.owned,
                ..owned
            },
            in_use: Gear {
                unnamed: unnamed.in_use,
                ..in_use
            },
            ..profile
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct UnnamedGear {
    owned: UnnamedParts,
    in_use: UnnamedParts,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum SlotRead {
    Decoded,
    Empty,
}

impl SlotRead {
    const fn of(receipt: &ReadReceipt) -> Self {
        match &receipt.outcome {
            ReadOutcome::Decoded(_) => Self::Decoded,
            ReadOutcome::Empty { .. } => Self::Empty,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum CartridgeImage {
    Preserved,
    Changed,
}

impl CartridgeImage {
    fn compare(before: &Cartridge, after: &Cartridge) -> Self {
        if before == after {
            Self::Preserved
        } else {
            Self::Changed
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum CheckWords {
    Preserved,
    Changed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum ResumedRun {
    MatchesUninterrupted,
    Diverges,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum ReencodedPayload {
    MatchesRead,
    DiffersFromRead,
}

#[derive(Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct SlotSpec {
    words: Option<Vec<u16>>,
    run: Option<RunFields>,
    primary: Option<[u16; 2]>,
    mirror: Option<[u16; 2]>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
enum Code {
    Name(String),
    Raw(u16),
}

macro_rules! facts {
    ($name:ident { $($field:ident: $kind:ty),* $(,)? }) => {
        #[derive(Debug, Default, PartialEq, Deserialize)]
        #[serde(deny_unknown_fields)]
        struct $name {
            $($field: Option<$kind>,)*
        }

        impl $name {
            fn check(&self, id: &str, observed: &Self) {
                $(if let Some(want) = &self.$field {
                    assert_eq!(
                        Some(want),
                        observed.$field.as_ref(),
                        "{id}: {}",
                        stringify!($field)
                    );
                })*
            }
        }
    };
}

facts! { Facts {
    slot_reads: Vec<SlotRead>,
    cursor: String,
    slot: String,
    selection: [u16; 2],
    energy: u16,
    capacity: u16,
    destination: Code,
    read: SlotRead,
    cartridge_image: CartridgeImage,
    cleared: Vec<String>,
    check_words: CheckWords,
    second_read: SlotRead,
    inspected: Vec<String>,
    mark: MarkName,
    demos: u8,
    image_digest: String,
    area: Code,
    station: StationId,
    kept_profile: u16,
    saved_map: u16,
    tail: u16,
    primary: [u16; 2],
    mirror: [u16; 2],
    play_time: [u8; 4],
    placement_disabled: u16,
    startup_word: u16,
    maps_collected: Vec<Area>,
    pending_primary: [u16; 2],
    pending_mirror: [u16; 2],
    pending_digest: String,
    copied_words: Vec<u16>,
    working_profile: u16,
    working_map: u16,
    choice_digest: String,
    pending_selection: [u16; 2],
    choice_stage: ChoiceStage,
    resumed_run: ResumedRun,
    reencoded_payload: ReencodedPayload,
    settings: Vec<ShownSetting>,
    begins: String,
    directions: Vec<String>,
    reserve_mode: String,
    spare_supply_word: u16,
    unnamed_gear: UnnamedGear,
}}

facts! { FrameFacts {
    menu: MenuInspection,
    slot_reads: Vec<SlotRead>,
    cursor: String,
    cleared: Vec<String>,
    selection: [u16; 2],
    active: String,
    run: String,
    pending: String,
    settings: Vec<ShownSetting>,
    primary: [u16; 2],
    mirror: [u16; 2],
    destination: Code,
    area: Code,
    station: StationId,
    cartridge_image: CartridgeImage,
    begins: String,
}}

#[derive(Deserialize)]
#[serde(tag = "screen", rename_all = "kebab-case", deny_unknown_fields)]
enum FrameSpec {
    Loading { step: LoadStep },
    Choosing { chosen: Option<SlotLabel> },
    Options { settings: Vec<ShownSetting> },
    Flight { phase: Option<FlightFrame> },
    Arrival(vector_file::EmptyTable),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FrameCheck {
    frame: FrameSpec,
    after: ExpectedFacts,
}

#[derive(Deserialize)]
#[serde(try_from = "FrameFacts")]
struct ExpectedFacts(FrameFacts);

impl TryFrom<FrameFacts> for ExpectedFacts {
    type Error = String;

    fn try_from(facts: FrameFacts) -> Result<Self, Self::Error> {
        if facts == FrameFacts::default() {
            Err("expected at least one fact after the frame".to_owned())
        } else {
            Ok(Self(facts))
        }
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum AuthoredAction {
    Storage(storage::Group),
    Boundary(boundary::Group),
    Single(SingleAction),
    Work(Box<WorkAction>),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkAction {
    work: NonEmpty<FrameCheck>,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum SingleAction {
    Read,
    ReadTwice,
    Boot,
    Menu,
    Choose,
    ChooseThenSave,
    Save,
    ResumeSave,
    ResumeChoice,
}

#[derive(Clone, Copy, Deserialize)]
enum Entry {
    EncodeRun,
    BootFiles,
    ReadSlot,
    MenuFiles,
    MenuInspectsFiles,
    ChooseFile,
    ChoiceRecorded,
    StartRoute,
    SettingsFollowMenu,
    WriteFile,
    ArrivalSaves,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorInput {
    id: String,
    entries: NonEmpty<Entry>,
    row: Option<String>,
    frames: Option<NonEmpty<u32>>,
    action: Option<AuthoredAction>,
    want: Option<Facts>,
    setup: Option<Setup>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Setup {
    slot: Option<SlotLabel>,
    slot_a: Option<SlotSpec>,
    slot_b: Option<SlotSpec>,
    slot_c: Option<SlotSpec>,
    mark: Option<MarkName>,
    selection: Option<[u16; 2]>,
    retained_fill: Option<u8>,
    spare_word: Option<u16>,
    run: Option<RunFields>,
    live_map: Option<u8>,
    working: Option<RunFields>,
    changed_after_checkpoint: Option<RunFields>,
}

#[derive(Deserialize)]
#[serde(try_from = "VectorInput")]
struct Vector {
    id: String,
    action: Action,
    setup: Setup,
}

enum Action {
    Storage(storage::Group),
    Boundary(boundary::Group),
    Work(NonEmpty<FrameCheck>),
    Single(SingleAction, Facts),
    Observed {
        at: OracleStop,
        row: String,
        _frames: NonEmpty<u32>,
        want: Option<Facts>,
    },
}

impl TryFrom<VectorInput> for Vector {
    type Error = String;

    fn try_from(input: VectorInput) -> Result<Self, Self::Error> {
        if input.id.trim().is_empty() {
            Err("missing vector id".to_owned())
        } else if input.want == Some(Facts::default()) {
            Err("expected at least one fact in want".to_owned())
        } else {
            Self::from_input(input)
        }
    }
}

impl Vector {
    fn from_input(input: VectorInput) -> Result<Self, String> {
        let action = match (input.action, input.frames, input.row, input.want) {
            (Some(AuthoredAction::Storage(group)), None, None, None) if input.setup.is_none() => {
                Ok(Action::Storage(group))
            }
            (Some(AuthoredAction::Boundary(group)), None, None, None) if input.setup.is_none() => {
                Ok(Action::Boundary(group))
            }
            (Some(AuthoredAction::Work(steps)), None, None, None) => Ok(Action::Work(steps.work)),
            (Some(AuthoredAction::Single(action)), None, None, Some(want)) => {
                Ok(Action::Single(action, want))
            }
            (None, Some(frames), Some(row), want) => Ok(Action::Observed {
                at: input.entries.first().oracle_stop()?,
                row,
                _frames: frames,
                want,
            }),
            _ => Err(
                "expected paired work, an action with expectations, or an observation row with frames"
                    .to_owned(),
            ),
        }?;
        Ok(Self {
            id: input.id,
            setup: match input.setup {
                Some(setup) => Ok(setup),
                None if matches!(action, Action::Storage(_)) => Ok(Setup::default()),
                None if matches!(action, Action::Boundary(_)) => Ok(boundary::setup()),
                None => Err("missing setup"),
            }?,
            action,
        })
    }
}

#[derive(Clone, Copy, Deserialize, Debug, PartialEq, Eq, Ord, PartialOrd)]
enum SlotLabel {
    A,
    B,
    C,
}

impl SlotLabel {
    const fn slot(self) -> Slot {
        match self {
            Self::A => Slot::First,
            Self::B => Slot::Second,
            Self::C => Slot::Third,
        }
    }
}

fn slot_name(slot: Slot) -> String {
    match slot {
        Slot::First => "A",
        Slot::Second => "B",
        Slot::Third => "C",
    }
    .to_owned()
}

#[derive(Clone, Copy, Deserialize)]
enum DestinationName {
    Intro,
    InPlay,
    CeresArrival,
    ZebesFlight,
}

const fn destination_code(name: DestinationName) -> u16 {
    match name {
        DestinationName::Intro => fixture::INTRO,
        DestinationName::InPlay => fixture::IN_PLAY,
        DestinationName::CeresArrival => fixture::CERES_ARRIVAL,
        DestinationName::ZebesFlight => fixture::ZEBES_FLIGHT,
    }
}

#[derive(Clone, Copy, Deserialize)]
enum AreaName {
    Crateria,
    Ceres,
}

const fn area_code(name: AreaName) -> u16 {
    match name {
        AreaName::Crateria => fixture::CRATERIA,
        AreaName::Ceres => fixture::CERES,
    }
}

fn button_named(name: &str) -> Binding {
    let button = ControllerButton::from_name(name);
    assert_ne!(button, None, "unknown button {name}");
    Binding::Button(button.expect("a known button"))
}

fn button_name(binding: Binding) -> String {
    match binding {
        Binding::Button(button) => format!("{button:?}"),
        Binding::Unrecognized(value) => format!("{value:?}"),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum ReserveModeName {
    Unset,
    Auto,
    Manual,
}

const fn reserve_mode_named(name: ReserveModeName) -> Stored<ReserveMode> {
    Stored::Known(match name {
        ReserveModeName::Unset => ReserveMode::NoTank,
        ReserveModeName::Auto => ReserveMode::Automatic,
        ReserveModeName::Manual => ReserveMode::Manual,
    })
}

fn reserve_mode_name(mode: Stored<ReserveMode>) -> String {
    match mode {
        Stored::Known(ReserveMode::NoTank) => "unset".to_owned(),
        Stored::Known(ReserveMode::Automatic) => "auto".to_owned(),
        Stored::Known(ReserveMode::Manual) => "manual".to_owned(),
        Stored::Unrecognized(value) => format!("{value:?}"),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum ShownSetting {
    Japanese,
    WeaponReset,
    Moonwalk,
}

fn settings_named(names: &[ShownSetting]) -> Settings {
    let on = |wanted| names.contains(&wanted);
    let special = |name| {
        if names.contains(&name) {
            SpecialSetting::On
        } else {
            SpecialSetting::Off
        }
    };
    Settings {
        language: if on(ShownSetting::Japanese) {
            Language::Japanese
        } else {
            Language::English
        },
        weapon_reset: special(ShownSetting::WeaponReset),
        moonwalk: special(ShownSetting::Moonwalk),
    }
}

fn settings_names(settings: Settings) -> Vec<ShownSetting> {
    [
        if settings.language == Language::Japanese {
            Some(ShownSetting::Japanese)
        } else {
            None
        },
        if settings.weapon_reset == SpecialSetting::On {
            Some(ShownSetting::WeaponReset)
        } else {
            None
        },
        if settings.moonwalk == SpecialSetting::On {
            Some(ShownSetting::Moonwalk)
        } else {
            None
        },
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn begins_name(begins: Option<FileBegins>) -> String {
    match begins {
        Some(FileBegins::Intro) => "intro",
        Some(FileBegins::Escape) => "escape",
        Some(FileBegins::CeresArrival) => "ceres-arrival",
        Some(FileBegins::InPlay) => "in-play",
        None => "none",
    }
    .to_owned()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum MarkName {
    Completed,
    Incomplete,
    Other,
}

const fn mark_named(name: MarkName) -> u8 {
    match name {
        MarkName::Completed => fixture::COMPLETED,
        MarkName::Incomplete => fixture::INCOMPLETE,
        MarkName::Other => fixture::OTHER,
    }
}

fn payload_of(mut words: Vec<u16>) -> EncodedRun {
    words.resize(PAYLOAD_WORDS, 0);
    EncodedRun::new(words).unwrap()
}

fn run_words(run: &RunFields) -> EncodedRun {
    const UNENCODED: &str = "only a working profile gives unencoded words";
    assert_eq!(run.directions, None, "{UNENCODED}");
    assert_eq!(run.reserve_mode, None, "{UNENCODED}");
    assert_eq!(run.spare_supply_word, None, "{UNENCODED}");
    assert_eq!(run.unnamed_gear, None, "{UNENCODED}");
    payload_of((0..PAYLOAD_WORDS).map(|at| run_word(run, at)).collect())
}

fn run_word(run: &RunFields, at: usize) -> u16 {
    match at {
        fixture::ENERGY => run.energy,
        fixture::CAPACITY => run.capacity,
        fixture::DESTINATION => Some(destination_code(
            run.destination.unwrap_or(DestinationName::Intro),
        )),
        fixture::AREA => Some(area_code(run.area.unwrap_or(AreaName::Crateria))),
        fixture::STATION => run.station,
        fixture::KEPT_PROFILE => run.kept_profile,
        fixture::PLACEMENT_DISABLED => run.placement_disabled,
        fixture::STARTUP_WORD => run.startup_word,
        fixture::EVENT => run.event,
        fixture::BOSS => run.boss,
        fixture::ITEM_COUNT => run.item_count,
        fixture::MAP => run.map,
        fixture::TAIL => run.tail,
        _ => None,
    }
    .unwrap_or(0)
}

const NO_SELECTION: [u16; 2] = [u16::MAX, u16::MAX];

fn pair_of(words: Option<[u16; 2]>) -> CheckPair {
    let [sum, complement] = words.unwrap_or_default();
    CheckPair { sum, complement }
}

const fn pair_words(original: CheckPair, copy: RetainedCheck) -> [u16; 2] {
    let pair = original.update(copy);
    [pair.sum, pair.complement]
}

fn record_of(supplied: Option<&SlotSpec>) -> ImageSlot {
    let blank = SlotSpec::default();
    let spec = match supplied {
        Some(authored) => authored,
        None => &blank,
    };
    assert_eq!(
        spec.run.as_ref().and(spec.words.as_ref()),
        None,
        "a slot takes either words or a run"
    );
    let payload = match (&spec.words, &spec.run) {
        (Some(words), _) => payload_of(words.clone()),
        (None, Some(run)) => run_words(run),
        (None, None) => EncodedRun::zeroed(),
    };
    ImageSlot {
        payload,
        primary: pair_of(spec.primary),
        mirror: pair_of(spec.mirror),
    }
}

impl Setup {
    fn spec(&self, slot: Slot) -> Option<&SlotSpec> {
        match slot {
            Slot::First => self.slot_a.as_ref(),
            Slot::Second => self.slot_b.as_ref(),
            Slot::Third => self.slot_c.as_ref(),
        }
    }

    fn slot(&self) -> Slot {
        self.slot
            .map(SlotLabel::slot)
            .expect("the vector names a slot")
    }

    fn cartridge(&self) -> ImageData {
        let [slot_word, check_word] = self.selection.unwrap_or(NO_SELECTION);
        let fill = self.retained_fill.unwrap_or(0);
        let spare_word = self.spare_word.unwrap_or(0);
        ImageData {
            slots: EnumMap::from_fn(|slot| record_of(self.spec(slot))),
            selection: RememberedSelection {
                slot_word,
                check_word,
            },
            mark: mark_of(mark_named(self.mark.unwrap_or(DEFAULT_MARK))),
            retained: RetainedCartridgeData {
                bytes: RetainedBytes::new(Vec::from_iter(std::iter::repeat_n(
                    fill,
                    RETAINED_BYTES,
                )))
                .unwrap(),
                spare_words: [spare_word; SPARE_WORDS],
            },
        }
    }

    fn owner(&self) -> SaveFiles<Fixture> {
        let fields = self.working.clone().unwrap_or_default();
        let unencoded = RunFields {
            directions: None,
            reserve_mode: None,
            spare_supply_word: None,
            unnamed_gear: None,
            ..fields
        };
        let working = Fixture::decode(&run_words(&unencoded));
        let profile = fields.working_profile(working.profile);
        SaveFiles::new(
            Fixture::Legacy,
            SaveFilesState::power_on(
                self.cartridge().admit(),
                WorkingRun {
                    profile,
                    maps: working.maps,
                },
            ),
        )
    }

    fn live_run(&self, fields: &RunFields) -> SaveInput {
        let snapshot = Fixture::decode(&run_words(fields));
        SaveInput {
            cut: cut_for(&snapshot),
            snapshot,
            explored: fixture::map_with(self.live_map.unwrap_or(0)),
        }
    }
}

struct SaveInput {
    cut: SaveCut,
    snapshot: RunSnapshot,
    explored: ExploredCells,
}

impl SaveInput {
    fn live(&self) -> LiveRun<'_> {
        LiveRun {
            snapshot: &self.snapshot,
            explored: &self.explored,
        }
    }
}

impl Vector {
    fn owner(&self) -> SaveFiles<Fixture> {
        self.setup.owner()
    }
}

fn cut_for(run: &RunSnapshot) -> SaveCut {
    let cut = known_cut(run);
    assert_ne!(
        cut, None,
        "no cut saves {:?} in {:?}",
        run.restart.destination, run.restart.area
    );
    cut.expect("a cut saves the restart")
}

const fn known_cut(run: &RunSnapshot) -> Option<SaveCut> {
    match (run.restart.destination, run.restart.area) {
        (Destination::CeresArrival, _) => Some(SaveCut::CeresArrival),
        (Destination::ZebesFlight, StoredArea::Known(area)) => Some(SaveCut::CeresEscape {
            area,
            station: run.restart.station,
        }),
        (_, _) => None,
    }
}

fn digest(setup: &Setup, cartridge: &Cartridge) -> String {
    let bytes =
        Sha256::digest(Fixture::image(&setup.render(Fixture::Legacy, cartridge)).as_slice());
    bytes.into_iter().fold(String::new(), with_hex)
}

fn with_hex(mut hex: String, byte: u8) -> String {
    write!(hex, "{byte:02x}").unwrap();
    hex
}

fn raw_code(value: OpaqueValue) -> Code {
    match value {
        OpaqueValue::Byte(byte) => Code::Raw(u16::from(byte)),
        OpaqueValue::Word(word) => Code::Raw(word),
    }
}

fn code_of_destination(destination: Destination) -> Code {
    match destination {
        Destination::Unrecognized(value) => raw_code(value),
        named @ (Destination::Intro
        | Destination::InPlay
        | Destination::CeresArrival
        | Destination::ZebesFlight) => Code::Name(format!("{named:?}")),
    }
}

fn code_of_area(area: StoredArea) -> Code {
    match area {
        StoredArea::Known(known) => Code::Name(format!("{known:?}")),
        StoredArea::Unrecognized(value) => raw_code(value),
    }
}

fn observe_run(facts: Facts, run: &RunSnapshot) -> Facts {
    let profile = &run.profile;
    let time = profile.play_time;
    Facts {
        destination: Some(code_of_destination(run.restart.destination)),
        area: Some(code_of_area(run.restart.area)),
        station: Some(run.restart.station),
        energy: Some(profile.energy.count),
        capacity: Some(profile.energy.capacity),
        kept_profile: profile.retained.words().first().copied(),
        saved_map: Some(u16::from(fixture::kept_map_byte(&run.maps))),
        tail: run.tail.words().first().copied(),
        play_time: Some([
            time.hours.get(),
            time.minutes.get(),
            time.seconds.get(),
            time.frames.get(),
        ]),
        placement_disabled: Some(profile.placement_disabled),
        startup_word: Some(profile.startup_word),
        maps_collected: Some(run.progress.maps_collected.members().collect()),
        settings: Some(settings_names(profile.settings)),
        directions: Some(direction_names(profile)),
        reserve_mode: Some(reserve_mode_name(profile.reserve_mode)),
        spare_supply_word: Some(profile.spare_supply_word),
        unnamed_gear: Some(UnnamedGear {
            owned: profile.owned.unnamed,
            in_use: profile.in_use.unnamed,
        }),
        ..facts
    }
}

fn direction_names(profile: &PlayerProfile) -> Vec<String> {
    [
        MoveDirection::Up,
        MoveDirection::Down,
        MoveDirection::Left,
        MoveDirection::Right,
    ]
    .map(|direction| button_name(profile.directions[direction]))
    .to_vec()
}

fn trimmed(payload: &EncodedRun) -> Vec<u16> {
    let words = payload.as_slice();
    let Some(last) = words.iter().rposition(|&word| word != 0) else {
        return Vec::new();
    };
    words.iter().take(last.saturating_add(1)).copied().collect()
}

fn cleared_slots(before: &Cartridge, after: &Cartridge) -> Vec<String> {
    EnumMap::<Slot, ()>::default()
        .into_iter()
        .map(|(slot, ())| slot)
        .filter(|&slot| is_cleared(&before.slots[slot].payload, &after.slots[slot].payload))
        .map(slot_name)
        .collect()
}

fn is_cleared(was: &StoredRun, is: &StoredRun) -> bool {
    was != is && is == &Fixture::Legacy.cleared()
}

fn check_words(before: &Cartridge, after: &Cartridge) -> CheckWords {
    if before
        .slots
        .iter()
        .all(|(slot, was)| has_same_checks(was, &after.slots[slot]))
    {
        CheckWords::Preserved
    } else {
        CheckWords::Changed
    }
}

fn has_same_checks(was: &SlotRecord, is: &SlotRecord) -> bool {
    was.primary == is.primary && was.mirror == is.mirror
}

fn observe_cartridge(setup: &Setup, facts: Facts, before: &Cartridge, after: &Cartridge) -> Facts {
    Facts {
        cartridge_image: Some(CartridgeImage::compare(before, after)),
        cleared: Some(cleared_slots(before, after)),
        check_words: Some(check_words(before, after)),
        selection: Some(selection_words(after.selection)),
        image_digest: Some(digest(setup, after)),
        ..facts
    }
}

fn observe_working(facts: Facts, owner: &SaveFiles<Fixture>) -> Facts {
    let working = &owner.state.working;
    Facts {
        working_profile: working.profile.retained.words().first().copied(),
        working_map: Some(u16::from(fixture::kept_map_byte(&working.maps))),
        ..facts
    }
}

fn observe_start(
    setup: &Setup,
    facts: Facts,
    owner: &SaveFiles<Fixture>,
    start: &StartData,
) -> Facts {
    let run_facts = observe_run(facts, &start.run);
    let slot = owner.state.active.expect("a choice sets the active slot");
    let original = record_of(setup.spec(slot));
    let record = &owner.state.cartridge.slots[slot];
    Facts {
        slot: Some(slot_name(slot)),
        read: Some(SlotRead::of(&start.receipt)),
        begins: Some(begins_name(start.begins())),
        copied_words: Some(trimmed(&render_payload(
            Fixture::Legacy,
            original.payload,
            &start.receipt.copied,
        ))),
        primary: Some(pair_words(original.primary, record.primary)),
        mirror: Some(pair_words(original.mirror, record.mirror)),
        ..run_facts
    }
}

fn read(vector: &Vector, times: usize) -> Facts {
    let mut owner = vector.owner();
    let before = owner.state.cartridge.clone();
    let receipts: Vec<ReadReceipt> = (0..times)
        .map(|_| owner.read_slot(vector.setup.slot()).unwrap())
        .collect();
    let receipt = receipts.first().expect("the slot is read at least once");
    let original = record_of(vector.setup.spec(receipt.slot)).payload;
    assert_eq!(receipt.copied, Fixture::admit(&original));
    let receipt_facts = Facts {
        read: Some(SlotRead::of(receipt)),
        second_read: receipts.get(1).map(SlotRead::of),
        copied_words: Some(trimmed(&original)),
        reencoded_payload: Some(
            if Fixture::Legacy.encode(&receipt.copied.run) == Ok(original) {
                ReencodedPayload::MatchesRead
            } else {
                ReencodedPayload::DiffersFromRead
            },
        ),
        ..Facts::default()
    };
    let outcome_facts = match &receipt.outcome {
        ReadOutcome::Decoded(run) => observe_run(receipt_facts, run),
        &ReadOutcome::Empty { area, station } => Facts {
            area: Some(code_of_area(StoredArea::Known(area))),
            station: Some(station),
            ..receipt_facts
        },
    };
    let cartridge_facts = observe_cartridge(
        &vector.setup,
        outcome_facts,
        &before,
        &owner.state.cartridge,
    );
    observe_working(cartridge_facts, &owner)
}

fn boot(vector: &Vector) -> Facts {
    let mut owner = vector.owner();
    let before = owner.state.cartridge.clone();
    let report = owner.boot_files().unwrap();
    let mark = owner.state.cartridge.mark;
    let facts = Facts {
        inspected: Some(report.inspected.iter().map(|r| slot_name(r.slot)).collect()),
        mark: [MarkName::Completed, MarkName::Incomplete, MarkName::Other]
            .into_iter()
            .find(|&name| mark_of(mark_named(name)) == image_mark(mark)),
        demos: Some(report.demos.sets()),
        ..Facts::default()
    };
    observe_cartridge(&vector.setup, facts, &before, &owner.state.cartridge)
}

fn menu_facts(owner: &mut SaveFiles<Fixture>) -> Facts {
    let report = owner.menu_files().unwrap();
    Facts {
        cursor: Some(slot_name(report.cursor)),
        slot_reads: Some(report.receipts.iter().map(SlotRead::of).collect()),
        ..Facts::default()
    }
}

fn menu(vector: &Vector) -> Facts {
    let mut owner = vector.owner();
    let before = owner.state.cartridge.clone();
    let facts = menu_facts(&mut owner);
    observe_cartridge(&vector.setup, facts, &before, &owner.state.cartridge)
}

fn loaded(progress: ChoiceProgress) -> Box<StartData> {
    progress
        .into_loaded()
        .expect("the choice was asked to load")
}

fn choose(vector: &Vector) -> Facts {
    let mut owner = vector.owner();
    let before = owner.state.cartridge.clone();
    let menu = menu_facts(&mut owner);
    let progress = owner.choose_file(vector.setup.slot(), ChoiceStage::ChoiceLoaded);
    let start = loaded(progress.unwrap());
    let cartridge = observe_cartridge(&vector.setup, menu, &before, &owner.state.cartridge);
    observe_start(&vector.setup, cartridge, &owner, &start)
}

fn choose_then_save(vector: &Vector) -> Facts {
    let mut owner = vector.owner();
    let before = owner.state.cartridge.clone();
    let menu = menu_facts(&mut owner);
    let progress = owner.choose_file(vector.setup.slot(), ChoiceStage::ChoiceLoaded);
    let start = loaded(progress.unwrap());
    let choice = Facts {
        choice_digest: Some(digest(&vector.setup, &owner.state.cartridge)),
        ..menu
    };
    let blank = ExploredCells::zeroed();
    owner
        .write_file(
            SaveCut::CeresArrival,
            LiveRun {
                snapshot: &start.run,
                explored: &blank,
            },
            WriteStage::ChecksWritten,
        )
        .unwrap();
    let cartridge = observe_cartridge(&vector.setup, choice, &before, &owner.state.cartridge);
    observe_start(&vector.setup, cartridge, &owner, &start)
}

fn restored(owner: SaveFiles<Fixture>) -> SaveFiles<Fixture> {
    let text = toml::to_string(&owner.state).unwrap();
    let rules = owner.rules;
    drop(owner);
    SaveFiles::new(rules, toml::from_str(&text).unwrap())
}

fn observe_saved(setup: &Setup, facts: Facts, owner: &SaveFiles<Fixture>, slot: Slot) -> Facts {
    let original = record_of(setup.spec(slot));
    let record = &owner.state.cartridge.slots[slot];
    let run_facts = observe_run(facts, &record.payload.run);
    Facts {
        slot: owner.state.active.map(slot_name),
        primary: Some(pair_words(original.primary, record.primary)),
        mirror: Some(pair_words(original.mirror, record.mirror)),
        ..run_facts
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SavePath {
    Continuous,
    Resume,
}

fn pending_facts(setup: &Setup, pending_owner: &SaveFiles<Fixture>, slot: Slot) -> Facts {
    let image = setup.render(pending_owner.rules, &pending_owner.state.cartridge);
    let record = &image.slots[slot];
    Facts {
        pending_primary: Some([record.primary.sum, record.primary.complement]),
        pending_mirror: Some([record.mirror.sum, record.mirror.complement]),
        pending_digest: Some(digest(setup, &pending_owner.state.cartridge)),
        ..Facts::default()
    }
}

fn resumed_after_checkpoint(
    vector: &Vector,
    pending_owner: SaveFiles<Fixture>,
) -> SaveFiles<Fixture> {
    let setup = &vector.setup;
    let mut resumed = restored(pending_owner);
    let changed = setup.changed_after_checkpoint.clone().unwrap_or_default();
    let later = setup.live_run(&changed);
    let refused = resumed.write_file(later.cut, later.live(), WriteStage::ChecksWritten);
    assert_eq!(refused, Err(Refusal::ActionPending), "{}", vector.id);
    resumed
}

fn save(vector: &Vector, path: SavePath) -> Facts {
    let slot = vector.setup.slot();
    let initial = vector.owner();
    let initial_state = initial.state;
    let mut pending_owner = SaveFiles {
        state: SaveFilesState {
            active: Some(slot),
            ..initial_state
        },
        ..initial
    };
    let before = pending_owner.state.cartridge.clone();
    let mut continuous = pending_owner.clone();
    let setup = &vector.setup;
    let run = setup.live_run(setup.run.as_ref().expect("a save's run"));
    pending_owner
        .write_file(run.cut, run.live(), WriteStage::PayloadWritten)
        .unwrap();
    let pending = pending_facts(setup, &pending_owner, slot);
    let mut owner = if path == SavePath::Resume {
        resumed_after_checkpoint(vector, pending_owner)
    } else {
        pending_owner
    };
    owner.continue_write().unwrap();
    continuous
        .write_file(run.cut, run.live(), WriteStage::ChecksWritten)
        .unwrap();
    let comparison = Facts {
        resumed_run: Some(if owner == continuous {
            ResumedRun::MatchesUninterrupted
        } else {
            ResumedRun::Diverges
        }),
        ..pending
    };
    let cartridge = observe_cartridge(&vector.setup, comparison, &before, &owner.state.cartridge);
    observe_saved(&vector.setup, cartridge, &owner, slot)
}

fn resume_choice(vector: &Vector) -> Facts {
    let slot = vector.setup.slot();
    let mut owner = vector.owner();
    let before = owner.state.cartridge.clone();
    let menu = menu_facts(&mut owner);
    let mut continuous = owner.clone();
    let pending = record_choice(vector, &mut owner, slot, menu);
    let mut restored_owner = restored(owner);
    let start = restored_owner.continue_choice().unwrap();
    let whole = loaded(
        continuous
            .choose_file(slot, ChoiceStage::ChoiceLoaded)
            .unwrap(),
    );
    let comparison = Facts {
        resumed_run: Some(
            if restored_owner == continuous && &start == whole.as_ref() {
                ResumedRun::MatchesUninterrupted
            } else {
                ResumedRun::Diverges
            },
        ),
        ..pending
    };
    let cartridge = observe_cartridge(
        &vector.setup,
        comparison,
        &before,
        &restored_owner.state.cartridge,
    );
    observe_start(&vector.setup, cartridge, &restored_owner, &start)
}

enum OracleStop {
    Boot,
    Inspect(MenuStop),
}

enum MenuStop {
    Inspected,
    Choose(ChoiceStop),
}

enum ChoiceStop {
    Started,
    Options,
    Save,
}

impl Entry {
    fn oracle_stop(self) -> Result<OracleStop, String> {
        Ok(match self {
            Self::EncodeRun => Err("encoding requires a boundary action")?,
            Self::BootFiles | Self::ReadSlot => OracleStop::Boot,
            Self::MenuFiles | Self::MenuInspectsFiles => OracleStop::Inspect(MenuStop::Inspected),
            Self::ChooseFile | Self::ChoiceRecorded | Self::StartRoute => {
                OracleStop::Inspect(MenuStop::Choose(ChoiceStop::Started))
            }
            Self::SettingsFollowMenu => OracleStop::Inspect(MenuStop::Choose(ChoiceStop::Options)),
            Self::WriteFile | Self::ArrivalSaves => {
                OracleStop::Inspect(MenuStop::Choose(ChoiceStop::Save))
            }
        })
    }
}

fn blank_owner() -> SaveFiles<Fixture> {
    let blank = BatteryImage::new(Vec::from_iter(std::iter::repeat_n(0, IMAGE_BYTES))).unwrap();
    let cartridge = Fixture::cartridge(&blank);
    let working = Fixture::decode(&EncodedRun::zeroed());
    SaveFiles::new(
        Fixture::Legacy,
        SaveFilesState::power_on(
            cartridge.admit(),
            WorkingRun {
                profile: working.profile,
                maps: working.maps,
            },
        ),
    )
}

fn work(owner: &mut SaveFiles<Fixture>, frame: FrameOfWork) -> SaveWork {
    owner.frame_of_work(frame).unwrap()
}

fn oracle(id: &str, stop: &OracleStop, row: &str) -> Facts {
    let mut owner = blank_owner();
    let _ = owner.boot_files().unwrap();
    match stop {
        OracleStop::Boot => Facts::default(),
        OracleStop::Inspect(menu) => inspect_oracle_menu(id, menu, row, &mut owner),
    }
}

fn inspect_oracle_menu(
    id: &str,
    stop: &MenuStop,
    row: &str,
    owner: &mut SaveFiles<Fixture>,
) -> Facts {
    let menu = oracle_menu(id, owner);
    match stop {
        MenuStop::Inspected => menu,
        MenuStop::Choose(next) => {
            let choosing = FrameOfWork::FileSelect(FileSelectFrame::Menu(Some(Slot::First)));
            let started = started_file(work(owner, choosing));
            assert_ne!(
                started, None,
                "{id}: the frame a file is chosen in starts it"
            );
            let start = started.expect("the frame a file is chosen in starts it");
            let selection = owner.state.cartridge.selection;
            let selection_facts = Facts {
                selection: Some(selection_words(selection)),
                ..menu
            };
            let start_facts = observe_start(&Setup::default(), selection_facts, owner, &start);
            match next {
                ChoiceStop::Started => start_facts,
                ChoiceStop::Options => observe_oracle_options(owner, start_facts),
                ChoiceStop::Save => {
                    oracle_save(id, row, owner, &start.run);
                    start_facts
                }
            }
        }
    }
}

fn oracle_menu(id: &str, owner: &mut SaveFiles<Fixture>) -> Facts {
    let inspecting = FrameOfWork::FileSelect(FileSelectFrame::Loading(LoadStep::Step3));
    let inspected = inspected_menu(work(owner, inspecting));
    assert_ne!(inspected, None, "{id}: the fourth frame of work inspects");
    let report = inspected.expect("the fourth frame of work inspects");
    Facts {
        cursor: Some(slot_name(report.cursor)),
        slot_reads: Some(report.receipts.iter().map(SlotRead::of).collect()),
        ..Facts::default()
    }
}

fn inspected_menu(work: SaveWork) -> Option<MenuReport> {
    match work {
        SaveWork::Inspected(report) => Some(report),
        SaveWork::Nothing
        | SaveWork::SelectionWritten
        | SaveWork::Started(_)
        | SaveWork::SettingsFollowed
        | SaveWork::PayloadWritten
        | SaveWork::Saved => None,
    }
}

fn started_file(work: SaveWork) -> Option<Box<StartData>> {
    match work {
        SaveWork::Started(start) => Some(start),
        SaveWork::Nothing
        | SaveWork::Inspected(_)
        | SaveWork::SelectionWritten
        | SaveWork::SettingsFollowed
        | SaveWork::PayloadWritten
        | SaveWork::Saved => None,
    }
}

fn observe_oracle_options(owner: &mut SaveFiles<Fixture>, start_facts: Facts) -> Facts {
    let _ = work(
        owner,
        FrameOfWork::Options(settings_named(&[ShownSetting::Moonwalk])),
    );
    let run = owner.state.run.as_ref().expect("a started run");
    Facts {
        settings: Some(settings_names(run.profile.settings)),
        ..start_facts
    }
}

fn oracle_save(id: &str, row: &str, owner: &mut SaveFiles<Fixture>, run: &RunSnapshot) {
    if row == "any-ceres-arrival" {
        let handing_on = FrameOfWork::Flight(FlightFrame::HandsOn);
        assert_eq!(work(owner, handing_on), SaveWork::Saved, "{id}");
    } else {
        escape_save(owner, run);
    }
}

fn escape_save(owner: &mut SaveFiles<Fixture>, run: &RunSnapshot) {
    let cut = SaveCut::CeresEscape {
        area: Area::Crateria,
        station: StationId(0),
    };
    let blank_map = ExploredCells::zeroed();
    owner
        .write_file(
            cut,
            LiveRun {
                snapshot: run,
                explored: &blank_map,
            },
            WriteStage::ChecksWritten,
        )
        .unwrap();
}

fn frame_of(spec: &FrameSpec) -> FrameOfWork {
    match spec {
        &FrameSpec::Loading { step } => FrameOfWork::FileSelect(FileSelectFrame::Loading(step)),
        FrameSpec::Choosing { chosen } => {
            FrameOfWork::FileSelect(FileSelectFrame::Menu(chosen.map(SlotLabel::slot)))
        }
        FrameSpec::Options { settings } => FrameOfWork::Options(settings_named(settings)),
        FrameSpec::Flight { phase } => FrameOfWork::Flight(phase.unwrap_or(FlightFrame::Continues)),
        FrameSpec::Arrival(_) => FrameOfWork::Arrival,
    }
}

fn pending_name(pending: PendingAction) -> String {
    match pending {
        PendingAction::Idle => "none",
        PendingAction::Choice(_) => "choice",
        PendingAction::Write { .. } => "write",
    }
    .to_owned()
}

fn active_name(active: Option<Slot>) -> String {
    let Some(slot) = active else {
        return "none".to_owned();
    };
    slot_name(slot)
}

fn observe_frame(
    setup: &Setup,
    owner: &SaveFiles<Fixture>,
    before: &Cartridge,
    done: &SaveWork,
) -> FrameFacts {
    let state_facts = observe_frame_state(&owner.state, before);
    let work_facts = observe_frame_work(state_facts, done);
    observe_frame_slot(setup, work_facts, &owner.state)
}

fn observe_frame_state(state: &SaveFilesState, before: &Cartridge) -> FrameFacts {
    let after = &state.cartridge;
    FrameFacts {
        menu: Some(match state.menu {
            save_files::MenuInspection::Inspected { .. } => MenuInspection::Inspected,
            save_files::MenuInspection::Uninspected => MenuInspection::Uninspected,
        }),
        cleared: Some(cleared_slots(before, after)),
        selection: Some(selection_words(after.selection)),
        active: Some(active_name(state.active)),
        run: Some(
            match state.run {
                Some(_) => "ready",
                None => "none",
            }
            .to_owned(),
        ),
        pending: Some(pending_name(state.pending)),
        settings: state
            .run
            .as_ref()
            .map(|run| settings_names(run.profile.settings)),
        cartridge_image: Some(CartridgeImage::compare(before, after)),
        ..FrameFacts::default()
    }
}

fn observe_frame_work(state_facts: FrameFacts, done: &SaveWork) -> FrameFacts {
    match done {
        SaveWork::Inspected(report) => FrameFacts {
            cursor: Some(slot_name(report.cursor)),
            slot_reads: Some(report.receipts.iter().map(SlotRead::of).collect()),
            ..state_facts
        },
        SaveWork::Started(start) => FrameFacts {
            begins: Some(begins_name(start.begins())),
            ..state_facts
        },
        SaveWork::Nothing
        | SaveWork::SelectionWritten
        | SaveWork::SettingsFollowed
        | SaveWork::PayloadWritten
        | SaveWork::Saved => state_facts,
    }
}

fn observe_frame_slot(setup: &Setup, work_facts: FrameFacts, state: &SaveFilesState) -> FrameFacts {
    match state.active {
        Some(slot) => {
            let original = record_of(setup.spec(slot));
            let record = &state.cartridge.slots[slot];
            let saved = record.payload.run.restart;
            FrameFacts {
                primary: Some(pair_words(original.primary, record.primary)),
                mirror: Some(pair_words(original.mirror, record.mirror)),
                destination: Some(code_of_destination(saved.destination)),
                area: Some(code_of_area(saved.area)),
                station: Some(saved.station),
                ..work_facts
            }
        }
        None => work_facts,
    }
}

fn frames(vector: &Vector, frames: &NonEmpty<FrameCheck>) {
    let mut owner = vector.owner();
    for (
        at,
        FrameCheck {
            frame,
            after: ExpectedFacts(after),
        },
    ) in frames.iter().enumerate()
    {
        let before = owner.state.cartridge.clone();
        let done = owner.frame_of_work(frame_of(frame)).unwrap();
        let observed = observe_frame(&vector.setup, &owner, &before, &done);
        after.check(&format!("{} frame {at}", vector.id), &observed);
    }
}

fn run_vector(vector: &Vector) -> Result<(), boundary::Failure> {
    match &vector.action {
        Action::Observed { at, row, want, .. } => {
            let observed = oracle(&vector.id, at, row);
            if let Some(value) = want {
                value.check(&vector.id, &observed);
            }
        }
        Action::Storage(group) => group.run(),
        Action::Boundary(group) => group.run(vector)?,
        Action::Work(steps) => frames(vector, steps),
        Action::Single(action, want) => {
            let observed = match action {
                SingleAction::Read => read(vector, 1),
                SingleAction::ReadTwice => read(vector, 2),
                SingleAction::Boot => boot(vector),
                SingleAction::Menu => menu(vector),
                SingleAction::Choose => choose(vector),
                SingleAction::ChooseThenSave => choose_then_save(vector),
                SingleAction::Save => save(vector, SavePath::Continuous),
                SingleAction::ResumeSave => save(vector, SavePath::Resume),
                SingleAction::ResumeChoice => resume_choice(vector),
            };
            want.check(&vector.id, &observed);
        }
    }
    Ok(())
}

fn vectors() -> NonEmpty<Vector> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct VectorFile {
        vector: NonEmpty<Vector>,
    }
    let file: VectorFile = vector_file::load("save-files").expect("the vector file reads");
    file.vector
}

#[test]
fn every_vector_passes() -> Result<(), boundary::Failure> {
    let cases = vectors();
    boundary::validate(&cases)?;
    storage::validate(&cases);
    for vector in cases {
        run_vector(&vector)?;
    }
    Ok(())
}

fn decode_action(action: &str) -> Result<Vector, toml::de::Error> {
    toml::from_str(&format!(
        "id = \"sequence\"\nentries = [\"MenuInspectsFiles\"]\naction = {action}\nsetup = {{}}\n"
    ))
}

#[test]
fn authored_work_requires_actions_with_expectations() {
    for action in [
        "{ work = [] }",
        r#""read""#,
        r#"{ work = [{ frame = { screen = "loading", step = "Step2" } }] }"#,
        r#"{ work = [{ frame = { screen = "loading", step = "Step2" }, after = {} }] }"#,
        r#"{ work = [{ frame = { screen = "loading", step = "Step4" }, after = { cleared = [] } }] }"#,
    ] {
        assert_ne!(decode_action(action).err(), None, "{action}");
    }
}

#[test]
fn recorded_observations_require_a_row_and_frames() {
    let header = "id = \"observed\"\nentries = [\"BootFiles\"]\nsetup = {}\n";
    for observation in [
        "",
        "row = \"any-power-on\"\nframes = []\n",
        "frames = [0]\n",
    ] {
        assert_ne!(
            toml::from_str::<Vector>(&format!("{header}{observation}")).err(),
            None,
            "incomplete observation"
        );
    }
    let vector: Vector =
        toml::from_str(&format!("{header}row = \"any-power-on\"\nframes = [0]\n")).unwrap();
    assert_eq!(run_vector(&vector), Ok(()));
}

#[test]
fn one_authored_frame_can_expect_no_cleared_slots() {
    let vector = decode_action(
        r#"{ work = [{ frame = { screen = "loading", step = "Step2" }, after = { cleared = [] } }] }"#,
    )
    .unwrap();
    assert_eq!(run_vector(&vector), Ok(()));
}

#[test]
#[should_panic(expected = "sequence frame 0: menu")]
fn wrong_authored_frame_expectation_fails() {
    let vector = decode_action(
        r#"{ work = [{ frame = { screen = "loading", step = "Step2" }, after = { menu = "Inspected" } }] }"#,
    )
    .unwrap();
    assert_eq!(run_vector(&vector), Ok(()));
}

#[test]
fn an_arbitrary_image_round_trips_byte_for_byte() {
    let bytes: Vec<u8> = (0..IMAGE_BYTES)
        .map(|at| u8::try_from(at.wrapping_mul(31) % 251).unwrap())
        .collect();
    let image = BatteryImage::new(bytes).unwrap();
    assert_eq!(Fixture::image(&Fixture::cartridge(&image)), image);
}

#[test]
fn requests_wait_for_a_pending_action_and_a_choice_for_the_menu() {
    let mut owner = blank_owner();
    assert_eq!(
        owner.choose_file(Slot::First, ChoiceStage::ChoiceLoaded),
        Err(Refusal::MenuUninspected)
    );
    let _ = owner.menu_files().unwrap();
    let _ = owner
        .choose_file(Slot::Second, ChoiceStage::SelectionWritten)
        .unwrap();
    assert_eq!(owner.read_slot(Slot::First), Err(Refusal::ActionPending));
    assert_eq!(owner.boot_files(), Err(Refusal::ActionPending));
    assert_eq!(owner.continue_write(), Err(Refusal::NothingToComplete));
    let _ = owner.continue_choice().unwrap();
    assert_eq!(owner.continue_choice(), Err(Refusal::NothingToComplete));
}
fn image_mark(mark: Completion) -> CompletionMark {
    mark_of(match mark {
        Completion::Completed => fixture::COMPLETED,
        Completion::Incomplete => fixture::INCOMPLETE,
        Completion::Other => fixture::OTHER,
    })
}
fn selection_words(selection: Option<Slot>) -> [u16; 2] {
    let Some(slot) = selection else {
        return NO_SELECTION;
    };
    let n = match slot {
        Slot::First => 0,
        Slot::Second => 1,
        Slot::Third => 2,
    };
    [n, !n]
}
impl CheckPair {
    const fn admit(self) -> RetainedCheck {
        if self.sum == !self.complement {
            RetainedCheck::Complete(CheckValue(self.sum))
        } else {
            RetainedCheck::Malformed
        }
    }
    const fn update(self, copy: RetainedCheck) -> Self {
        match copy {
            RetainedCheck::Malformed => self,
            RetainedCheck::Complete(CheckValue(sum)) => Self {
                sum,
                complement: !sum,
            },
        }
    }
}
impl ImageData {
    fn admit(&self) -> Cartridge {
        let n = self.selection.slot_word;
        let selection = if n & self.selection.check_word == 0 {
            [Slot::First, Slot::Second, Slot::Third]
                .get(usize::from(n))
                .copied()
        } else {
            None
        };
        let mark = if self.mark == mark_of(fixture::COMPLETED) {
            Completion::Completed
        } else if self.mark == mark_of(fixture::INCOMPLETE) {
            Completion::Incomplete
        } else {
            Completion::Other
        };
        Cartridge {
            selection,
            mark,
            slots: EnumMap::from_fn(|slot| {
                let r = &self.slots[slot];
                SlotRecord {
                    payload: Fixture::admit(&r.payload),
                    primary: r.primary.admit(),
                    mirror: r.mirror.admit(),
                }
            }),
        }
    }
}
impl Setup {
    fn render(&self, format: Fixture, state: &Cartridge) -> ImageData {
        let raw = self.cartridge();
        let [slot_word, check_word] = selection_words(state.selection);
        let selection = if state.selection == raw.admit().selection {
            raw.selection
        } else {
            RememberedSelection {
                slot_word,
                check_word,
            }
        };
        let slots = raw
            .slots
            .map(|slot, old| render_slot(format, old, &state.slots[slot]));
        ImageData {
            slots,
            selection,
            mark: image_mark(state.mark),
            ..raw
        }
    }
}
fn render_payload(format: Fixture, old: EncodedRun, r: &StoredRun) -> EncodedRun {
    if Fixture::admit(&old) == *r {
        old
    } else if *r == format.cleared() {
        EncodedRun::zeroed()
    } else {
        format.encode(&r.run).unwrap()
    }
}

fn record_choice(
    vector: &Vector,
    owner: &mut SaveFiles<Fixture>,
    slot: Slot,
    menu: Facts,
) -> Facts {
    let progress = owner
        .choose_file(slot, ChoiceStage::SelectionWritten)
        .unwrap();
    let choice_stage = match progress {
        ChoiceProgress::SelectionWritten => ChoiceStage::SelectionWritten,
        ChoiceProgress::Loaded(_) => ChoiceStage::ChoiceLoaded,
    };
    let saved_selection = owner.state.cartridge.selection;
    Facts {
        choice_stage: Some(choice_stage),
        pending_selection: Some(selection_words(saved_selection)),
        pending_digest: Some(digest(&vector.setup, &owner.state.cartridge)),
        ..menu
    }
}
fn render_slot(format: Fixture, old: ImageSlot, r: &SlotRecord) -> ImageSlot {
    ImageSlot {
        payload: render_payload(format, old.payload, &r.payload),
        primary: old.primary.update(r.primary),
        mirror: old.mirror.update(r.mirror),
    }
}
