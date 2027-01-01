use std::collections::BTreeSet;

use enum_map::{Enum, EnumMap};
use serde::{Deserialize, Serialize};
use types::file_select::Slot;

use types::options::Settings;
use types::save_files::{Binding, ControlBindings, ExploredCells, OpaqueValue};
use types::supplies::{Ammo, ReserveMode, Selectable, Stock};
use types::{
    Area, Beam, BossKind, Event, Item, PlayFrames, PlayHours, PlayMinutes, PlaySeconds, PlayTime,
    Set, StationId,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckValue(pub u16);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RetainedCheck {
    Complete(CheckValue),
    Malformed,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Completion {
    Completed,
    Incomplete,
    Other,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapContribution {
    pub area: Area,
    pub position: u8,
    pub value: u8,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredRun {
    pub run: RunSnapshot,
    pub check: CheckValue,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlotRecord {
    pub payload: StoredRun,
    pub primary: RetainedCheck,
    pub mirror: RetainedCheck,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cartridge {
    pub slots: EnumMap<Slot, SlotRecord>,
    pub selection: Option<Slot>,
    pub mark: Completion,
}
impl Cartridge {
    pub(crate) const fn remember(&mut self, selection: Option<Slot>) {
        self.selection = selection;
    }

    pub(crate) const fn record_mark(&mut self, mark: Completion) {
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
    pub weapon: Option<Stored<Selectable>>,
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
    pub history: Vec<MapContribution>,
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
    Inspected { valid: Set<Slot>, cursor: Slot },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PendingAction {
    Idle,
    Choice(Slot),
    Write { slot: Slot, check: CheckValue },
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
