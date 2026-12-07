use crate::cut::CutEnd;
use crate::zebes::content::SubtitleChoice;
use render::Palette;
use render::colour_effects::ColourEffectsState;
use types::ceres_blackout::FinishedPasses;

use crate::departure::state::FlightDestination;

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
pub enum DepartureCut<Health, Sprites> {
    Scene(CutEnd, SceneReport<Health, Sprites>),
    Loader(LoaderWork),
}
