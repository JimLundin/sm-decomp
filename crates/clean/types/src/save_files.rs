use std::collections::BTreeSet;

use enum_map::{Enum, EnumMap};
use serde::{Deserialize, Serialize};

use crate::file_select::Slot;
use crate::options::Settings;
use crate::{
    Area, Beam, BossKind, ControllerButton, Event, Item, PlayFrames, PlayHours, PlayMinutes,
    PlaySeconds, PlayTime, Set, StationId,
};

pub const PAYLOAD_WORDS: usize = 814;
pub const MARK_BYTES: usize = 12;
pub const RETAINED_BYTES: usize = 3_260;
pub const SPARE_WORDS: usize = 4;
pub const IMAGE_BYTES: usize = 8_192;
pub const MAP_BYTES: usize = 256;

macro_rules! fixed_length {
    ($name:ident, $value:ty, $vec:literal, $len:ident, $doc:literal) => {
        #[doc = $doc]
        #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(try_from = $vec, into = $vec)]
        pub struct $name(Vec<$value>);

        impl $name {
            #[must_use]
            pub fn new(values: Vec<$value>) -> Option<Self> {
                (values.len() == $len).then_some(Self(values))
            }

            #[must_use]
            pub fn zeroed() -> Self {
                Self(vec![0; $len])
            }

            #[must_use]
            pub fn as_slice(&self) -> &[$value] {
                &self.0
            }

            pub fn as_mut_slice(&mut self) -> &mut [$value] {
                &mut self.0
            }
        }

        impl TryFrom<Vec<$value>> for $name {
            type Error = &'static str;

            fn try_from(values: Vec<$value>) -> Result<Self, Self::Error> {
                Self::new(values).ok_or(concat!(stringify!($name), " has the wrong length"))
            }
        }

        impl From<$name> for Vec<$value> {
            fn from(run: $name) -> Self {
                run.0
            }
        }
    };
}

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
fixed_length!(
    ExploredCells,
    u8,
    "Vec<u8>",
    MAP_BYTES,
    "One area's explored cells, the saved grid: 256 bytes, each covering eight cells. Zeroed, \
     it is blank."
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompletionMark(pub [u8; MARK_BYTES]);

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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OpaqueValue {
    Byte(u8),
    Word(u16),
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Supply {
    pub current: u16,
    pub maximum: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum Ammunition {
    Missiles,
    SuperMissiles,
    PowerBombs,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SelectedWeapon {
    Nothing,
    Missiles,
    SuperMissiles,
    PowerBombs,
    GrappleBeam,
    XRayScope,
    Unrecognized(OpaqueValue),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum Control {
    Shoot,
    Jump,
    Run,
    ItemCancel,
    ItemSelect,
    AimUp,
    AimDown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum MoveDirection {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Binding {
    Button(ControllerButton),
    Unrecognized(OpaqueValue),
}

pub type ControlBindings = EnumMap<Control, Binding>;

#[must_use]
pub fn default_controls() -> ControlBindings {
    EnumMap::from_fn(|control| match control {
        Control::Shoot => Binding::Button(ControllerButton::X),
        Control::Jump => Binding::Button(ControllerButton::A),
        Control::Run => Binding::Button(ControllerButton::B),
        Control::ItemCancel => Binding::Button(ControllerButton::Y),
        Control::ItemSelect => Binding::Button(ControllerButton::Select),
        Control::AimDown => Binding::Button(ControllerButton::L),
        Control::AimUp => Binding::Button(ControllerButton::R),
    })
}

pub type DirectionBindings = EnumMap<MoveDirection, Binding>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReserveMode {
    Unset,
    Automatic,
    Manual,
    Unrecognized(OpaqueValue),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerProfile {
    pub owned: Gear,
    pub in_use: Gear,
    pub controls: ControlBindings,
    pub directions: DirectionBindings,
    pub settings: Settings,
    pub energy: Supply,
    pub reserves: Supply,
    pub reserve_mode: ReserveMode,
    pub spare_supply_word: u16,
    pub ammunition: EnumMap<Ammunition, Supply>,
    pub weapon: SelectedWeapon,
    pub play_time: PlayTime,
    pub placement_disabled: u16,
    pub startup_word: u16,
    pub retained: RetainedWords,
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

pub type RememberedMaps = EnumMap<Area, ExploredCells>;

#[must_use]
pub fn blank_maps() -> RememberedMaps {
    EnumMap::from_fn(|_| ExploredCells::zeroed())
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunSnapshot {
    pub profile: PlayerProfile,
    pub progress: Progress,
    pub maps: RememberedMaps,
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
    pub maps: RememberedMaps,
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
}

pub const NO_PLAY_TIME: PlayTime = PlayTime {
    hours: PlayHours::ZERO,
    minutes: PlayMinutes::ZERO,
    seconds: PlaySeconds::ZERO,
    frames: PlayFrames::ZERO,
};
