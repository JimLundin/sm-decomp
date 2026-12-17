use crate::modes::departure::cut::{
    DepartureCut, LoadAsk, LoaderWork, SceneReport, StationStage, flight_carries,
};
use crate::modes::departure::outcome::{CutTaken, RandomDraw};
use crate::modes::departure::state::{
    DepartureScene, DepartureState, LoadStage, NextCut, StationCuts,
};
use rooms::{LandingLoadEntry, NamedStart};
use scenes::cut::CutEnd;
use scenes::zebes::HandOn;
use shared_random::{RandomSequence, advance_random};
use types::DoorwayId;

pub fn take_cut<Health, Sprites>(
    state: &mut DepartureState,
    random: &mut RandomSequence,
    cut: DepartureCut<Health, Sprites>,
) -> CutTaken<Health, Sprites> {
    let taken = match cut {
        DepartureCut::Scene(end, report) => scene_cut(state, end, report),
        DepartureCut::Loader(work) => loader_cut(state, work),
    };
    if taken.draw() == RandomDraw::Drawn {
        advance_random(random);
    }
    taken
}

fn scene_cut<Health, Sprites>(
    state: &mut DepartureState,
    end: CutEnd,
    report: SceneReport<Health, Sprites>,
) -> CutTaken<Health, Sprites> {
    match (state.scene, report) {
        (DepartureScene::Station(cuts), SceneReport::Station(station)) => {
            station_takes(state, cuts, station, end)
        }
        (DepartureScene::Station(_), SceneReport::HandedOff(hands_on)) => {
            flight_starts(state, end, hands_on)
        }
        (DepartureScene::Flight(destination), SceneReport::Flight(ask)) => {
            flight_takes(state, destination, end, ask)
        }
        (
            DepartureScene::Flight(destination),
            SceneReport::Station(_) | SceneReport::HandedOff(_),
        ) => flight_takes(state, destination, end, LoadAsk::NotAsked),
        (DepartureScene::Station(_), SceneReport::Flight(_))
        | (DepartureScene::Loading { .. }, _) => CutTaken::Refused,
    }
}

const fn station_takes<Health, Sprites>(
    state: &mut DepartureState,
    cuts: StationCuts,
    station: StationStage,
    end: CutEnd,
) -> CutTaken<Health, Sprites> {
    state.scene = DepartureScene::Station(StationCuts::Underway);
    state.entry_door = entry_door_kept(station, state.entry_door);
    state.next_cut = next_cut_after(end);
    CutTaken::Station(station_draw(cuts, station, end))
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

fn flight_starts<Health, Sprites>(
    state: &mut DepartureState,
    end: CutEnd,
    hands_on: HandOn<Health, Sprites>,
) -> CutTaken<Health, Sprites> {
    if !flight_carries(hands_on.destination) {
        return CutTaken::Refused;
    }
    state.scene = DepartureScene::Flight(hands_on.destination);
    let draw = flight_frame(state, end);
    CutTaken::FlightStarts(hands_on, draw)
}

fn flight_takes<Health, Sprites>(
    state: &mut DepartureState,
    destination: NamedStart,
    end: CutEnd,
    ask: LoadAsk,
) -> CutTaken<Health, Sprites> {
    let draw = flight_frame(state, end);
    if ask == LoadAsk::Asked {
        state.scene = DepartureScene::Loading {
            destination,
            load: LoadStage::Waiting,
        };
    }
    CutTaken::Flight(draw)
}

const fn flight_frame(state: &mut DepartureState, end: CutEnd) -> RandomDraw {
    let draw = match state.next_cut {
        NextCut::BeginsNewWork => RandomDraw::Drawn,
        NextCut::ContinuesWork => RandomDraw::Skipped,
    };
    state.next_cut = next_cut_after(end);
    draw
}

const fn next_cut_after(end: CutEnd) -> NextCut {
    match end {
        CutEnd::Finished => NextCut::BeginsNewWork,
        CutEnd::Unfinished => NextCut::ContinuesWork,
    }
}

const fn loader_cut<Health, Sprites>(
    state: &mut DepartureState,
    work: LoaderWork,
) -> CutTaken<Health, Sprites> {
    let DepartureScene::Loading { destination, load } = state.scene else {
        return CutTaken::Refused;
    };
    match (work, load, state.next_cut) {
        (LoaderWork::Open, LoadStage::Waiting, NextCut::BeginsNewWork) => {
            let entry = LandingLoadEntry {
                start: destination,
                entry_door: state.entry_door,
            };
            loader_accepted(state, destination, CutTaken::LoaderOpens(entry))
        }
        (LoaderWork::Continue, LoadStage::Opened, _) => {
            loader_accepted(state, destination, CutTaken::LoaderContinues)
        }
        (LoaderWork::Open, LoadStage::Waiting, NextCut::ContinuesWork)
        | (LoaderWork::Open, LoadStage::Opened, _)
        | (LoaderWork::Continue, LoadStage::Waiting, _) => CutTaken::Refused,
    }
}

const fn loader_accepted<Health, Sprites>(
    state: &mut DepartureState,
    destination: NamedStart,
    taken: CutTaken<Health, Sprites>,
) -> CutTaken<Health, Sprites> {
    state.scene = DepartureScene::Loading {
        destination,
        load: LoadStage::Opened,
    };
    state.next_cut = NextCut::ContinuesWork;
    taken
}
