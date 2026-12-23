use flow::modes::{CutOwner, CutTaken, DepartureScene, DepartureState, NextCut, StationCuts};
use serde::Deserialize;
use shared_random::{RandomNumber, RandomSequence};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(crate) enum StageName {
    Dark,
    Setup,
    Running,
    HandedOff,
}

pub(crate) const fn owner_of<Health, Sprites>(taken: &CutTaken<Health, Sprites>) -> CutOwner {
    match taken {
        CutTaken::Station(_) => CutOwner::Station,
        CutTaken::FlightStarts(..) | CutTaken::Flight(_) => CutOwner::Flight,
        CutTaken::LoaderOpens(_) | CutTaken::LoaderContinues | CutTaken::Refused => {
            CutOwner::Nobody
        }
    }
}

pub(crate) const SEED: RandomSequence = RandomSequence {
    number: RandomNumber(97),
};

pub(crate) const fn station_underway() -> DepartureState {
    DepartureState {
        scene: DepartureScene::Station(StationCuts::Underway),
        next_cut: NextCut::BeginsNewWork,
        entry_door: None,
    }
}
