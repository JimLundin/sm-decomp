use rooms::NamedStart;
use scenes::cut::CutEnd;
use scenes::zebes::HandOn;

const CARRIED_DESTINATION: NamedStart = NamedStart::LandingSite;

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
pub enum SceneReport<Health, Sprites> {
    Station(StationStage),
    HandedOff(HandOn<Health, Sprites>),
    Flight(LoadAsk),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DepartureCut<Health, Sprites> {
    Scene(CutEnd, SceneReport<Health, Sprites>),
    Loader(LoaderWork),
}

pub fn flight_carries(destination: NamedStart) -> bool {
    destination == CARRIED_DESTINATION
}
