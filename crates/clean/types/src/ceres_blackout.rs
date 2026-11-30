use enum_map::EnumMap;
use serde::{Deserialize, Serialize};

use crate::landing_load::Destination;
use crate::save_files::ExploredCells;
use crate::supplies::{Ammo, ReserveMode, Stock};
use crate::zebes::SubtitleChoice;
use crate::{Facing, Pair, Palette, Px, WholeEnergy};

const WHOLE_WAIT: u8 = 60;
const BRIGHTEST: u8 = 15;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct WaitPasses(u8);

impl WaitPasses {
    pub const WHOLE: Self = Self(WHOLE_WAIT);

    #[must_use]
    pub const fn new(passes: u8) -> Option<Self> {
        if passes >= 1 && passes <= WHOLE_WAIT {
            Some(Self(passes))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }

    #[must_use]
    pub const fn counted_down(self) -> Option<Self> {
        Self::new(self.0.saturating_sub(1))
    }
}

impl TryFrom<u8> for WaitPasses {
    type Error = &'static str;

    fn try_from(passes: u8) -> Result<Self, Self::Error> {
        Self::new(passes).ok_or("a platform wait must be 1 to 60 passes")
    }
}

impl From<WaitPasses> for u8 {
    fn from(wait: WaitPasses) -> Self {
        wait.get()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct BlackoutLevel(u8);

impl BlackoutLevel {
    pub const FULL: Self = Self(BRIGHTEST);

    #[must_use]
    pub const fn new(level: u8) -> Option<Self> {
        if level >= 1 && level <= BRIGHTEST {
            Some(Self(level))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }

    #[must_use]
    pub const fn lower(self) -> Option<Self> {
        Self::new(self.0.saturating_sub(1))
    }
}

impl TryFrom<u8> for BlackoutLevel {
    type Error = &'static str;

    fn try_from(level: u8) -> Result<Self, Self::Error> {
        Self::new(level).ok_or("a lit level must be 1 to 15")
    }
}

impl From<BlackoutLevel> for u8 {
    fn from(level: BlackoutLevel) -> Self {
        level.get()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlackoutLight {
    ForcedBlank,
    Lit(BlackoutLevel),
}

impl BlackoutLight {
    pub const FULL: Self = Self::Lit(BlackoutLevel::FULL);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimerCentiseconds(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimerActivity {
    Active,
    Retired,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlackoutTimer {
    pub time: TimerCentiseconds,
    pub activity: TimerActivity,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShaftStage {
    Rotating,
    Cleared,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimerSprite(pub u16);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreparedPicture {
    pub timer_sprites: Vec<TimerSprite>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublishedPicture {
    pub light: BlackoutLight,
    pub timer_sprites: Vec<TimerSprite>,
    pub colours: Palette,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkPass {
    Finished,
    Prepared(PreparedPicture),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlightRoute {
    ZebesFlight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FinishedPasses(pub u16);

impl FinishedPasses {
    #[must_use]
    pub const fn counted_up(self) -> Self {
        Self(self.0.wrapping_add(1))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusBarFrames(pub u8);

impl StatusBarFrames {
    #[must_use]
    pub const fn counted_up(self) -> Self {
        Self(self.0.wrapping_add(1))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlackoutPhase {
    Shaft,
    Hold(WaitPasses),
    Fade,
    AwaitBlank,
    Saving(FlightRoute),
    Explosion(FlightRoute),
    Dispatched(FlightRoute),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlackoutState {
    pub phase: BlackoutPhase,
    pub light: BlackoutLight,
    pub published: PublishedPicture,
    pub pass: WorkPass,
    pub timer: BlackoutTimer,
    pub shaft: ShaftStage,
    pub finished: FinishedPasses,
    pub status_bar_frames: StatusBarFrames,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Health {
    pub energy: WholeEnergy,
    pub capacity: WholeEnergy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mover {
    Player,
    StationElevator,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CountdownRuns {
    Counts,
    OnlyShows,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusBarStock(pub u16);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomName(pub String);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrdinaryHudInputs {
    pub capacity: WholeEnergy,
    pub reserve: WholeEnergy,
    pub reserve_mode: ReserveMode,
    pub ammunition: EnumMap<Ammo, Stock>,
    pub stock: StatusBarStock,
    pub facing: Facing,
    pub position: Pair<Px>,
    pub room: RoomName,
    pub map: ExploredCells,
    pub mini_map_runs: bool,
    pub mini_map_off: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HudEvent {
    ItemSelectPressed,
    ItemCancelPressed,
    Collected,
    SelectionDropped,
    NoClickReason,
    MiniMapTurnedOn,
    NewArea,
    BossEncountered,
    MotherBrainFalling,
    CountdownStarts,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusBarInputs {
    pub mover: Mover,
    pub energy: WholeEnergy,
    pub frame: StatusBarFrames,
    pub finished: FinishedPasses,
    pub countdown: CountdownRuns,
    pub ordinary: OrdinaryHudInputs,
    pub events: Vec<HudEvent>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CarriedRun {
    pub finished: FinishedPasses,
    pub health: Health,
    pub subtitles: SubtitleChoice,
    pub destination: Destination,
    pub sprites: Vec<TimerSprite>,
    pub colours: Palette,
}
