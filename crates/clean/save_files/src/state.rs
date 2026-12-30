use std::collections::BTreeSet;

use enum_map::{Enum, EnumMap};
use serde::{Deserialize, Serialize};
use types::file_select::Slot;
use types::fixed_length;
use types::options::Settings;
use types::save_files::{Binding, ControlBindings, ExploredCells, OpaqueValue};
use types::supplies::{Ammo, ReserveMode, Selectable, Stock};
use types::{
    Area, Beam, BossKind, Event, Item, PlayFrames, PlayHours, PlayMinutes, PlaySeconds, PlayTime,
    Set, StationId,
};

pub const PAYLOAD_WORDS: usize = 814;

pub const RETAINED_BYTES: usize = 3_260;

pub const SPARE_WORDS: usize = 4;

pub const MARK_BYTES: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompletionMark(pub [u8; MARK_BYTES]);

pub const IMAGE_BYTES: usize = 8_192;

fixed_length!(
    EncodedRun,
    u16,
    "Vec<u16>",
    PAYLOAD_WORDS,
    "A file's run as the format encodes it: all 814 unsigned 16-bit words, which the checks \
     sum. Zeroed, it is a cleared file."
);

fixed_length!(
    RetainedBytes,
    u8,
    "Vec<u8>",
    RETAINED_BYTES,
    "The cartridge's 3,260 opaque bytes, which no request changes."
);

fixed_length!(
    BatteryImage,
    u8,
    "Vec<u8>",
    IMAGE_BYTES,
    "The whole 8,192-byte battery image, as the format lays the cartridge out."
);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckPair {
    pub sum: u16,
    pub complement: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlotRecord {
    pub payload: EncodedRun,
    pub primary: CheckPair,
    pub mirror: CheckPair,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RememberedSelection {
    pub slot_word: u16,
    pub check_word: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RetainedCartridgeData {
    pub bytes: RetainedBytes,
    pub spare_words: [u16; SPARE_WORDS],
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cartridge {
    pub slots: EnumMap<Slot, SlotRecord>,
    pub selection: RememberedSelection,
    pub mark: CompletionMark,
    pub retained: RetainedCartridgeData,
}

impl Cartridge {
    pub(crate) const fn remember(&mut self, selection: RememberedSelection) {
        self.selection = selection;
    }

    pub(crate) const fn record_mark(&mut self, mark: CompletionMark) {
        self.mark = mark;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Destination {
    Intro,
    CeresArrival,
    ZebesFlight,
    InPlay,
    Unrecognized(OpaqueValue),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StoredArea {
    Known(Area),
    Unrecognized(OpaqueValue),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestartPoint {
    pub destination: Destination,
    pub area: StoredArea,
    pub station: StationId,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RetainedWords(pub Vec<u16>);

impl RetainedWords {
    #[must_use]
    pub const fn words(&self) -> &[u16] {
        self.0.as_slice()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnnamedParts(pub u16);

impl UnnamedParts {
    pub const NONE: Self = Self(0);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gear {
    pub items: Set<Item>,
    pub beams: Set<Beam>,
    pub unnamed: UnnamedParts,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum MoveDirection {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stored<T> {
    Known(T),
    Unrecognized(OpaqueValue),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerProfile {
    pub owned: Gear,
    pub in_use: Gear,
    pub controls: ControlBindings,
    pub directions: EnumMap<MoveDirection, Binding>,
    pub settings: Settings,
    pub energy: Stock,
    pub reserves: Stock,
    pub reserve_mode: Stored<ReserveMode>,
    pub spare_supply_word: u16,
    pub ammunition: EnumMap<Ammo, Stock>,
    pub weapon: Stored<Option<Selectable>>,
    pub play_time: PlayTime,
    pub placement_disabled: u16,
    pub startup_word: u16,
    pub retained: RetainedWords,
}

impl PlayerProfile {
    pub(crate) const fn follow_settings(&mut self, settings: Settings) {
        self.settings = settings;
    }

    pub const fn follow_controls(&mut self, controls: ControlBindings) {
        self.controls = controls;
    }

    pub const fn record_play_time(&mut self, play_time: PlayTime) {
        self.play_time = play_time;
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ContentFlags(pub BTreeSet<u16>);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Progress {
    pub events: Set<Event>,
    pub bosses: EnumMap<Area, Set<BossKind>>,
    pub item_count: u16,
    pub items: ContentFlags,
    pub changed_locations: ContentFlags,
    pub doors: ContentFlags,
    pub stations: ContentFlags,
    pub elevators: ContentFlags,
    pub maps_collected: Set<Area>,
    pub pass_through: RetainedWords,
}

#[must_use]
pub fn blank_maps() -> EnumMap<Area, ExploredCells> {
    EnumMap::from_array(std::array::repeat(ExploredCells::zeroed()))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunSnapshot {
    pub profile: PlayerProfile,
    pub progress: Progress,
    pub maps: EnumMap<Area, ExploredCells>,
    pub restart: RestartPoint,
    pub tail: RetainedWords,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DemoCount {
    Three,
    Four,
}

impl DemoCount {
    #[must_use]
    pub const fn sets(self) -> u8 {
        match self {
            Self::Three => 3,
            Self::Four => 4,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkingRun {
    pub profile: PlayerProfile,
    pub maps: EnumMap<Area, ExploredCells>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MenuInspection {
    Uninspected,
    Inspected,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PendingAction {
    Idle,
    Choice(Slot),
    Write { slot: Slot, pair: CheckPair },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveFilesState {
    pub cartridge: Cartridge,
    pub active: Option<Slot>,
    pub run: Option<RunSnapshot>,
    pub working: WorkingRun,
    pub menu: MenuInspection,
    pub pending: PendingAction,
}

impl SaveFilesState {
    pub fn commit(&mut self, next: Self) {
        *self = next;
    }

    #[must_use]
    pub const fn power_on(cartridge: Cartridge, working: WorkingRun) -> Self {
        Self {
            cartridge,
            active: None,
            run: None,
            working,
            menu: MenuInspection::Uninspected,
            pending: PendingAction::Idle,
        }
    }

    pub const fn activate(&mut self, slot: Slot) {
        self.active = Some(slot);
    }

    pub fn hold_run(&mut self, run: RunSnapshot) {
        self.run = Some(run);
    }
}

pub const NO_PLAY_TIME: PlayTime = PlayTime {
    hours: PlayHours::ZERO,
    minutes: PlayMinutes::ZERO,
    seconds: PlaySeconds::ZERO,
    frames: PlayFrames::ZERO,
};
