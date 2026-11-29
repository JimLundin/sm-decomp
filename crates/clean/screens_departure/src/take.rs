//! Spec: `SceneTakesTheCut`, `CinematicRandomDraws`, `EntryDoorForgotten`. Each cut goes to the
//! part whose turn it is; that part's rules decide whether it draws, what it starts or opens,
//! and whether the next cut begins new work.

use types::departure::{
    CarriedDestination, DepartureScene, DepartureState, EntryDoor, FlightDestination, LoadStage,
    NextCut, StationCuts,
};

use crate::cut::{Cut, CutEnd, LoadAsk, LoaderWork, SceneReport, StationHandsOn, StationStage};
use crate::outcome::{CutTaken, FlightStart, LoadOpening, RandomDraw};

/// Spec: `SceneTakesTheCut`. Hands one cut to the part whose turn it is and updates the State
/// it leaves. A refused cut leaves the State as it was.
pub fn take_cut<Health, Sprites>(
    state: &mut DepartureState,
    cut: Cut<Health, Sprites>,
) -> CutTaken<Health, Sprites> {
    match cut {
        Cut::Scene(end, report) => scene_cut(state, end, report),
        Cut::Loader(work) => loader_cut(state, work),
    }
}

/// Spec: `SceneTakesTheCut`. A scene cut: the station takes it until it hands off, then the
/// flight; while Loading, no scene takes it. While the flight runs, every scene cut is the
/// flight's, and only the flight's own report can ask for the load. A flight's report before
/// the station hands off starts nothing, so no part takes it.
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

/// Spec: `SceneTakesTheCut`. The station takes the cut: it draws by its own rule, its setup forgets the entry door, and
/// it has taken its first cut.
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

/// Spec: `CinematicRandomDraws`. The station draws once on its first cut; after that, never in
/// its dark opening, and in setup or running only on a cut that finishes.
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

/// Spec: `EntryDoorForgotten`. A cut that begins with the station in setup leaves the room
/// with no entry door; its dark opening and its running keep the door as it is.
const fn entry_door_kept(station: StationStage, door: EntryDoor) -> EntryDoor {
    match station {
        StationStage::Setup => EntryDoor::NoDoor,
        StationStage::Dark | StationStage::Running => door,
    }
}

/// Spec: `SceneTakesTheCut`. The station hands off: headed for the Landing Site, the flight
/// starts with the run handed on and keeps the destination, taking this cut as its first.
/// Headed back to Ceres, no flight starts and nothing changes.
fn flight_starts<Health, Sprites>(
    state: &mut DepartureState,
    end: CutEnd,
    hands_on: StationHandsOn<Health, Sprites>,
) -> CutTaken<Health, Sprites> {
    let destination = match hands_on.destination {
        FlightDestination::LandingSite => CarriedDestination::LandingSite,
        FlightDestination::BackToCeres => return CutTaken::Refused,
    };
    state.scene = DepartureScene::Flight(destination);
    let draw = flight_frame(state, end);
    let start = FlightStart {
        run: hands_on.run,
        destination,
    };
    CutTaken::FlightStarts(start, draw)
}

/// Spec: `SceneTakesTheCut`. The running flight takes the cut; asking for the load on it makes
/// the scene Loading, the load not yet open.
fn flight_takes<Health, Sprites>(
    state: &mut DepartureState,
    destination: CarriedDestination,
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

/// Spec: `CinematicRandomDraws`. A flight cut draws once when it begins new work, finished or
/// not, and not when it carries on; then its end decides the next cut.
const fn flight_frame(state: &mut DepartureState, end: CutEnd) -> RandomDraw {
    let draw = match state.next_cut {
        NextCut::BeginsNewWork => RandomDraw::Drawn,
        NextCut::ContinuesWork => RandomDraw::Skipped,
    };
    state.next_cut = next_cut_after(end);
    draw
}

/// Spec: `SceneTakesTheCut`. A scene cut that finishes makes the next cut begin new work; one
/// that doesn't makes it carry on.
const fn next_cut_after(end: CutEnd) -> NextCut {
    match end {
        CutEnd::Finished => NextCut::BeginsNewWork,
        CutEnd::Unfinished => NextCut::ContinuesWork,
    }
}

/// Spec: `SceneTakesTheCut`. A loader's cut, taken only while Loading: work that opens the
/// load is accepted on a cut that begins new work while it waits, work that continues it on
/// any cut once it is open. Anything else is refused. Loader cuts draw nothing.
const fn loader_cut<Health, Sprites>(
    state: &mut DepartureState,
    work: LoaderWork,
) -> CutTaken<Health, Sprites> {
    let DepartureScene::Loading { destination, load } = state.scene else {
        return CutTaken::Refused;
    };
    match (work, load, state.next_cut) {
        (LoaderWork::Open, LoadStage::Waiting, NextCut::BeginsNewWork) => {
            let opening = LoadOpening {
                destination,
                entry_door: state.entry_door,
            };
            loader_accepted(state, destination, CutTaken::LoaderOpens(opening))
        }
        (LoaderWork::Continue, LoadStage::Opened, _) => {
            loader_accepted(state, destination, CutTaken::LoaderContinues)
        }
        (LoaderWork::Open, LoadStage::Waiting, NextCut::ContinuesWork)
        | (LoaderWork::Open, LoadStage::Opened, _)
        | (LoaderWork::Continue, LoadStage::Waiting, _) => CutTaken::Refused,
    }
}

/// Spec: `SceneTakesTheCut`. An accepted loader cut leaves the load open, and the next cut
/// carries on its work: the load runs as one frame of work across its cuts.
const fn loader_accepted<Health, Sprites>(
    state: &mut DepartureState,
    destination: CarriedDestination,
    taken: CutTaken<Health, Sprites>,
) -> CutTaken<Health, Sprites> {
    state.scene = DepartureScene::Loading {
        destination,
        load: LoadStage::Opened,
    };
    state.next_cut = NextCut::ContinuesWork;
    taken
}
