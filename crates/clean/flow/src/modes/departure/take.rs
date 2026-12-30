use crate::modes::departure::cut::{LoadAsk, LoaderWork, StationStage, WorkDone};
use crate::modes::departure::outcome::{CutTaken, RandomDraw};
use crate::modes::departure::schedule::{ScheduledCut, Taker};
use crate::modes::departure::state::{
    DepartureScene, DepartureState, LoadStage, NextCut, StationCuts,
};
use rooms::LandingLoadEntry;
use scenes::cut::CutEnd;
use scenes::zebes::HandOn;
use shared_random::{RandomSequence, advance_random};
use types::DoorwayId;
use types::NamedStart;

pub fn finish_scene_cut<Health, Sprites>(
    state: &mut DepartureState,
    random: &mut RandomSequence,
    scheduled: ScheduledCut<Health, Sprites>,
    done: WorkDone,
) -> CutTaken<Health, Sprites> {
    let before = *state;
    match scheduled.taker {
        Taker::Station { cuts, stage } => {
            state.commit(random, station_takes(before, cuts, stage, done.end()))
        }
        Taker::FlightStarts(hands_on) => {
            state.commit(random, flight_starts(before, done.end(), hands_on))
        }
        Taker::Flight(destination) => state.commit(random, flight_takes(before, destination, done)),
        Taker::Refused => CutTaken::Refused,
    }
}

impl DepartureState {
    fn commit<Health, Sprites>(
        &mut self,
        random: &mut RandomSequence,
        transition: DepartureTransition<Health, Sprites>,
    ) -> CutTaken<Health, Sprites> {
        let DepartureTransition { next, taken } = transition;
        *self = next;
        if taken.draw() == RandomDraw::Drawn {
            let _ = advance_random(random);
        }
        taken
    }

    const fn open_load<Health, Sprites>(
        &mut self,
        destination: NamedStart,
        taken: CutTaken<Health, Sprites>,
    ) -> CutTaken<Health, Sprites> {
        *self = Self {
            scene: DepartureScene::Loading {
                destination,
                load: LoadStage::Opened,
            },
            next_cut: NextCut::ContinuesWork,
            entry_door: self.entry_door,
        };
        taken
    }
}

struct DepartureTransition<Health, Sprites> {
    next: DepartureState,
    taken: CutTaken<Health, Sprites>,
}

const fn station_takes<Health, Sprites>(
    state: DepartureState,
    cuts: StationCuts,
    station: StationStage,
    end: CutEnd,
) -> DepartureTransition<Health, Sprites> {
    DepartureTransition {
        next: DepartureState {
            scene: DepartureScene::Station(StationCuts::Underway),
            entry_door: entry_door_kept(station, state.entry_door),
            next_cut: next_cut_after(end),
        },
        taken: CutTaken::Station(station_draw(cuts, station, end)),
    }
}

const fn station_draw(cuts: StationCuts, station: StationStage, end: CutEnd) -> RandomDraw {
    match (cuts, station, end) {
        (StationCuts::FirstToCome, _, _)
        | (StationCuts::Underway, StationStage::Setup | StationStage::Running, CutEnd::Finished) => {
            RandomDraw::Drawn
        }
        (StationCuts::Underway, StationStage::Dark, _)
        | (
            StationCuts::Underway,
            StationStage::Setup | StationStage::Running,
            CutEnd::Unfinished,
        ) => RandomDraw::Skipped,
    }
}

const fn entry_door_kept(station: StationStage, door: Option<DoorwayId>) -> Option<DoorwayId> {
    match station {
        StationStage::Setup => None,
        StationStage::Dark | StationStage::Running => door,
    }
}

const fn flight_starts<Health, Sprites>(
    state: DepartureState,
    end: CutEnd,
    hands_on: HandOn<Health, Sprites>,
) -> DepartureTransition<Health, Sprites> {
    let draw = flight_draw(state.next_cut);
    DepartureTransition {
        next: DepartureState {
            scene: DepartureScene::Flight(hands_on.destination),
            next_cut: next_cut_after(end),
            entry_door: state.entry_door,
        },
        taken: CutTaken::FlightStarts(hands_on, draw),
    }
}

const fn flight_takes<Health, Sprites>(
    state: DepartureState,
    destination: NamedStart,
    done: WorkDone,
) -> DepartureTransition<Health, Sprites> {
    let draw = flight_draw(state.next_cut);
    let next_cut = next_cut_after(done.end());
    let scene = match done.load_ask() {
        LoadAsk::Asked => DepartureScene::Loading {
            destination,
            load: LoadStage::Waiting,
        },
        LoadAsk::NotAsked => state.scene,
    };
    DepartureTransition {
        next: DepartureState {
            scene,
            next_cut,
            entry_door: state.entry_door,
        },
        taken: CutTaken::Flight(draw),
    }
}

const fn flight_draw(next_cut: NextCut) -> RandomDraw {
    match next_cut {
        NextCut::BeginsNewWork => RandomDraw::Drawn,
        NextCut::ContinuesWork => RandomDraw::Skipped,
    }
}

const fn next_cut_after(end: CutEnd) -> NextCut {
    match end {
        CutEnd::Finished => NextCut::BeginsNewWork,
        CutEnd::Unfinished => NextCut::ContinuesWork,
    }
}

pub const fn take_loader_cut<Health, Sprites>(
    state: &mut DepartureState,
    work: LoaderWork,
) -> CutTaken<Health, Sprites> {
    let DepartureScene::Loading { destination, load } = state.scene else {
        return CutTaken::Refused;
    };
    match (work, load, state.next_cut) {
        (LoaderWork::Open, LoadStage::Waiting, NextCut::BeginsNewWork) => {
            let taken = CutTaken::LoaderOpens(LandingLoadEntry {
                start: destination,
                entry_door: state.entry_door,
            });
            state.open_load(destination, taken)
        }
        (LoaderWork::Continue, LoadStage::Opened, _) => {
            state.open_load(destination, CutTaken::LoaderContinues)
        }
        (LoaderWork::Open, LoadStage::Waiting, NextCut::ContinuesWork)
        | (LoaderWork::Open, LoadStage::Opened, _)
        | (LoaderWork::Continue, LoadStage::Waiting, _) => CutTaken::Refused,
    }
}
