use crate::departure::cut::InheritedRun;
use crate::departure::state::EntryDoor;
use rooms::NamedStart;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RandomDraw {
    Drawn,
    Skipped,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlightStart<Health, Sprites> {
    pub run: InheritedRun<Health, Sprites>,
    pub destination: NamedStart,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoadOpening {
    pub destination: NamedStart,
    pub entry_door: EntryDoor,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CutTaken<Health, Sprites> {
    Station(RandomDraw),
    FlightStarts(FlightStart<Health, Sprites>, RandomDraw),
    Flight(RandomDraw),
    LoaderOpens(LoadOpening),
    LoaderContinues,
    Refused,
}
