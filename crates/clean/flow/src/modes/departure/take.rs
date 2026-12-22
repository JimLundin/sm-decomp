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
    let taken = match scheduled.taker {
        Taker::Station { cuts, stage } => station_takes(state, cuts, stage, done.end()),
        Taker::FlightStarts(hands_on) => flight_starts(state, done.end(), hands_on),
        Taker::Flight(destination) => flight_takes(state, destination, done),
        Taker::Refused => CutTaken::Refused,
    };
    if taken.draw() == RandomDraw::Drawn {
        let _ = advance_random(random);
    }
    taken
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

const fn flight_starts<Health, Sprites>(
    state: &mut DepartureState,
    end: CutEnd,
    hands_on: HandOn<Health, Sprites>,
) -> CutTaken<Health, Sprites> {
    state.scene = DepartureScene::Flight(hands_on.destination);
    let draw = flight_frame(state, end);
    CutTaken::FlightStarts(hands_on, draw)
}

const fn flight_takes<Health, Sprites>(
    state: &mut DepartureState,
    destination: NamedStart,
    done: WorkDone,
) -> CutTaken<Health, Sprites> {
    let draw = flight_frame(state, done.end());
    if matches!(done.load_ask(), LoadAsk::Asked) {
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

pub const fn take_loader_cut<Health, Sprites>(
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
