//! The blackout in the Ceres shaft: the State the scene carries from the report that Samus
//! reached the elevator to the dispatch of the station explosion, saved and restored whole.
//!
//! The scene holds a work pass of the scheduler as either finished or prepared: a prepared pass
//! has run its room work and holds the picture that work drew until the display publishes it.
//!
//! It also holds what the scene hands others: the locked status bar's inputs to the HUD
//! (`StatusBarInputs`) and the run it carries to the explosion (`CarriedRun`).

use enum_map::EnumMap;
use serde::{Deserialize, Serialize};

use crate::landing_load::Destination;
use crate::save_files::{Ammunition, ExploredCells, ReserveMode, Supply};
use crate::zebes::SubtitleChoice;
use crate::{Facing, Pair, Palette, Px, WholeEnergy};

/// Spec: `ElevatorStopsSamus`. The platform wait, 60 room work passes.
const WHOLE_WAIT: u8 = 60;
/// The brightest lit level, 15.
const BRIGHTEST: u8 = 15;

/// Spec: `PlatformWait`. Room work passes left of the wait on the platform: 1 to 60.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct WaitPasses(u8);

impl WaitPasses {
    /// Spec: `ElevatorStopsSamus`. The whole wait, 60 passes.
    pub const WHOLE: Self = Self(WHOLE_WAIT);

    /// The wait of this many passes, if it is one (1 to 60).
    #[must_use]
    pub const fn new(passes: u8) -> Option<Self> {
        if passes >= 1 && passes <= WHOLE_WAIT {
            Some(Self(passes))
        } else {
            None
        }
    }

    /// Its passes.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }

    /// One pass off the wait: the passes still to wait, or none when the wait ends.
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

/// A lit level of the shaft's light: 1 (dimmest) to 15 (full).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct BlackoutLevel(u8);

impl BlackoutLevel {
    /// Full light, level 15.
    pub const FULL: Self = Self(BRIGHTEST);

    /// The level of this number, if it is a lit one (1 to 15).
    #[must_use]
    pub const fn new(level: u8) -> Option<Self> {
        if level >= 1 && level <= BRIGHTEST {
            Some(Self(level))
        } else {
            None
        }
    }

    /// Its number, 1 to 15.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }

    /// The lit level one below, or none below level 1.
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

/// The shaft's light: lit at a level, or forced blank (nothing shown, read as level 0).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlackoutLight {
    /// The display shows nothing.
    ForcedBlank,
    /// The picture shows at this level.
    Lit(BlackoutLevel),
}

impl BlackoutLight {
    /// The picture at full light.
    pub const FULL: Self = Self::Lit(BlackoutLevel::FULL);
}

/// The escape timer's remaining time, in hundredths of a second: its digits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimerCentiseconds(pub u32);

/// Whether the escape timer is still active: drawn, and counted by the timer's owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimerActivity {
    /// Drawn each pass.
    Active,
    /// Retired at the end of the save: no longer drawn, its digits kept.
    Retired,
}

/// Spec: `ElevatorStopsSamus`, `DepartureHandoff`. The escape timer as the scene holds it: the
/// time it froze at and whether it is still active.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlackoutTimer {
    /// Its digits: the time it shows.
    pub time: TimerCentiseconds,
    /// Whether it is still active.
    pub activity: TimerActivity,
}

/// Spec: `DepartureHandoff`. The rotating shaft's stage: running until the save completes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShaftStage {
    /// The shaft rotates and runs its actors, platform and beacon.
    Rotating,
    /// Cleared at the end of the save.
    Cleared,
}

/// A sprite of the timer's drawing, by its identity in the drawing owner's content.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimerSprite(pub u16);

/// The picture a room work pass drew: the room writes the display carries, and the timer's
/// sprites among them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreparedPicture {
    /// The timer's sprites, in drawing order.
    pub timer_sprites: Vec<TimerSprite>,
}

/// The picture the display last published: its light, the timer's sprites it shows and the
/// display's colours as that publication left them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublishedPicture {
    /// The light it shows at.
    pub light: BlackoutLight,
    /// The timer's sprites it shows, in drawing order.
    pub timer_sprites: Vec<TimerSprite>,
    /// The display's colours as the publication left them.
    pub colours: Palette,
}

/// Spec: `PlatformWait`. The scheduler's current work pass.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkPass {
    /// The last pass was published; the next room work begins a new one.
    Finished,
    /// Room work has run and its picture waits for the display's publication.
    Prepared(PreparedPicture),
}

/// Spec: `DepartureHandoff`. The destination the scene carries to the save and the explosion,
/// apart from the area and station she is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlightRoute {
    /// The gunship's flight to Zebes.
    ZebesFlight,
}

/// Spec: `DepartureHandoff`. The scheduler's count of finished work passes, wrapping from 65,535
/// to 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FinishedPasses(pub u16);

impl FinishedPasses {
    /// One more pass finished.
    #[must_use]
    pub const fn counted_up(self) -> Self {
        Self(self.0.wrapping_add(1))
    }
}

/// Spec: `CutsMakeWork`, `LockedStatusBar`. The status bar's frame count: carried from ordinary
/// play, one more for each published pass, wrapping from 255 to 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusBarFrames(pub u8);

impl StatusBarFrames {
    /// One more published pass.
    #[must_use]
    pub const fn counted_up(self) -> Self {
        Self(self.0.wrapping_add(1))
    }
}

/// Where the blackout has got to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlackoutPhase {
    /// Ordinary play in the shaft, until she reaches the elevator.
    Shaft,
    /// On the platform, with the room work passes left of the wait.
    Hold(WaitPasses),
    /// The light dims one level each room work pass.
    Fade,
    /// Forced blank, the pass suspended until the end of a vertical interval.
    AwaitBlank,
    /// The save is being written, the route carried.
    Saving(FlightRoute),
    /// The station explosion is pending with its route, dispatched once the final room
    /// picture is published.
    Explosion(FlightRoute),
    /// The explosion has been dispatched and owns the scene.
    Dispatched(FlightRoute),
}

/// Everything the blackout remembers from one work opportunity to the next. A caller may build
/// it at any value its types allow, read it back, carry it, save it and restore it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlackoutState {
    /// Where the scene has got to, with the wait or the route it carries.
    pub phase: BlackoutPhase,
    /// The light the scene intends: what the next publication shows.
    pub light: BlackoutLight,
    /// What the display last published.
    pub published: PublishedPicture,
    /// The current work pass, with its prepared picture.
    pub pass: WorkPass,
    /// The escape timer, frozen once she stops.
    pub timer: BlackoutTimer,
    /// The shaft's stage.
    pub shaft: ShaftStage,
    /// The scheduler's count of finished work passes.
    pub finished: FinishedPasses,
    /// The status bar's frame count.
    pub status_bar_frames: StatusBarFrames,
}

/// Her energy and its capacity, as Health holds them now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Health {
    /// Her energy now.
    pub energy: WholeEnergy,
    /// The most energy she can hold.
    pub capacity: WholeEnergy,
}

/// A HUD input: who moves her.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mover {
    /// The player, in ordinary play.
    Player,
    /// Spec: `LockedStatusBar`. The station's elevator holds her.
    StationElevator,
}

/// A HUD input: whether the escape countdown runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CountdownRuns {
    /// It counts down one more frame and is shown at its new value.
    Counts,
    /// Spec: `LockedStatusBar`. It is shown without counting.
    OnlyShows,
}

/// The HUD's stock as a frame begins, passed through as the HUD gave it; this scene's spec
/// doesn't say what it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusBarStock(pub u16);

/// The room she is in, by the name the room content gives it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomName(pub String);

/// Spec: `LockedStatusBar`. The HUD inputs the last ordinary frame left, which the locked bar
/// reads as they stand.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrdinaryHudInputs {
    /// Her energy capacity.
    pub capacity: WholeEnergy,
    /// Her reserve energy.
    pub reserve: WholeEnergy,
    /// Whether the reserve refills her by itself.
    pub reserve_mode: ReserveMode,
    /// Missiles, super missiles and power bombs: each count and capacity.
    pub ammunition: EnumMap<Ammunition, Supply>,
    /// Her stock as the frame begins.
    pub stock: StatusBarStock,
    /// Which way she faces.
    pub facing: Facing,
    /// Her position, in whole pixels.
    pub position: Pair<Px>,
    /// The room she is in.
    pub room: RoomName,
    /// The map she carries.
    pub map: ExploredCells,
    /// Whether the mini-map runs.
    pub mini_map_runs: bool,
    /// Whether the mini-map is off.
    pub mini_map_off: bool,
}

/// A kind of event the HUD reads. The HUD's own spec gives the data each one carries; the locked
/// bar reads none of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HudEvent {
    /// Item select pressed.
    ItemSelectPressed,
    /// Item cancel pressed.
    ItemCancelPressed,
    /// Something collected.
    Collected,
    /// A selection dropped.
    SelectionDropped,
    /// A reason for no click.
    NoClickReason,
    /// The mini-map turned on.
    MiniMapTurnedOn,
    /// A new area.
    NewArea,
    /// A boss encountered.
    BossEncountered,
    /// Mother Brain falling.
    MotherBrainFalling,
    /// The countdown starts.
    CountdownStarts,
}

/// Spec: `LockedStatusBar`. What the HUD reads to draw the status bar on a wait or dimming pass.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusBarInputs {
    /// Who moves her: the station's elevator holds her.
    pub mover: Mover,
    /// Her energy now, as Health leaves it.
    pub energy: WholeEnergy,
    /// The status bar's frame count as the pass begins.
    pub frame: StatusBarFrames,
    /// The count of finished frames: the finished passes as the pass begins.
    pub finished: FinishedPasses,
    /// The countdown only shows.
    pub countdown: CountdownRuns,
    /// The inputs the last ordinary frame left.
    pub ordinary: OrdinaryHudInputs,
    /// The HUD's events: none.
    pub events: Vec<HudEvent>,
}

/// Spec: `DepartureHandoff`. What the dispatch hands the explosion.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CarriedRun {
    /// The finished passes.
    pub finished: FinishedPasses,
    /// Her energy and its capacity.
    pub health: Health,
    /// The subtitle choice: Japanese subtitles when the language is Japanese.
    pub subtitles: SubtitleChoice,
    /// Where the flight route sends the explosion.
    pub destination: Destination,
    /// The published picture's sprites.
    pub sprites: Vec<TimerSprite>,
    /// The display's colours as the last publication left them.
    pub colours: Palette,
}
