use types::Palette;
use types::WholeEnergy;
use types::ceres_blackout::FinishedPasses;
use types::colour_effects::ColourEffectsState;
use types::departure::FlightDestination;
use types::zebes::SubtitleChoice;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CutEnd {
    Finished,
    Unfinished,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StationStage {
    Dark,
    Setup,
    Running,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadAsk {
    Asked,
    NotAsked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoaderWork {
    Open,
    Continue,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InheritedRun<Health, Sprites> {
    pub finished: FinishedPasses,
    pub health: Health,
    pub capacity: WholeEnergy,
    pub subtitles: SubtitleChoice,
    pub palette: Box<Palette>,
    pub sprites: Sprites,
    pub places: ColourEffectsState,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StationHandsOn<Health, Sprites> {
    pub run: InheritedRun<Health, Sprites>,
    pub destination: FlightDestination,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SceneReport<Health, Sprites> {
    Station(StationStage),
    HandedOff(StationHandsOn<Health, Sprites>),
    Flight(LoadAsk),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cut<Health, Sprites> {
    Scene(CutEnd, SceneReport<Health, Sprites>),
    Loader(LoaderWork),
}
