//! What a cut brings: whether it finished, what the scenes report as it begins, or the loader
//! work offered.

use types::Palette;
use types::WholeEnergy;
use types::ceres_blackout::FinishedPasses;
use types::colour_effects::ColourEffectsState;
use types::departure::FlightDestination;
use types::zebes::SubtitleChoice;

/// Whether a cut finished its frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CutEnd {
    /// The cut finished: the next cut begins new work.
    Finished,
    /// The cut didn't finish: the next cut carries on the same work.
    Unfinished,
}

/// The station's stage as a cut begins, while it has not handed off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StationStage {
    /// Its dark opening.
    Dark,
    /// Its setup.
    Setup,
    /// Running its scene.
    Running,
}

/// Whether the flight asked for the Landing Site load on its cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadAsk {
    /// The flight asked for the load.
    Asked,
    /// It didn't.
    NotAsked,
}

/// The loader work offered on a loader's cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoaderWork {
    /// Work that opens the load.
    Open,
    /// Work that continues a load already open.
    Continue,
}

/// The run the flight inherits from the station, passed on unchanged. `Health` is her Health,
/// as samus-health keeps it; `Sprites` are the sprites the station last published, as the
/// sprite drawing keeps them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InheritedRun<Health, Sprites> {
    /// The finished frame count, as the station's cuts left it.
    pub finished: FinishedPasses,
    /// Her Health.
    pub health: Health,
    /// Her energy capacity.
    pub capacity: WholeEnergy,
    /// The subtitle choice.
    pub subtitles: SubtitleChoice,
    /// The palette the station last published.
    pub palette: Box<Palette>,
    /// The sprites the station last published.
    pub sprites: Sprites,
    /// The colour effects' places, with the navigation light running in them.
    pub places: ColourEffectsState,
}

/// What the station hands on as it hands off: the run and where the gunship is headed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StationHandsOn<Health, Sprites> {
    /// The run the flight inherits.
    pub run: InheritedRun<Health, Sprites>,
    /// Where the gunship is headed.
    pub destination: FlightDestination,
}

/// What the scenes report as a scene cut begins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SceneReport<Health, Sprites> {
    /// The station has not handed off; it stands at this stage.
    Station(StationStage),
    /// The station has handed off, and hands on these values.
    HandedOff(StationHandsOn<Health, Sprites>),
    /// The flight runs, and says whether it asked for the load on this cut.
    Flight(LoadAsk),
}

/// One cut: a cut of the cinematics, or a loader's cut.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cut<Health, Sprites> {
    /// A scene cut: whether it finished, and what the scenes report.
    Scene(CutEnd, SceneReport<Health, Sprites>),
    /// A loader's cut, with the work offered.
    Loader(LoaderWork),
}
