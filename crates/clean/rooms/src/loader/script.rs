use serde::{Deserialize, Serialize};
use types::program::{Family, Frames, NoRow, Program, Step};

use crate::loader::state::LoadKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomLoading;

impl Family for RoomLoading {
    type Shows = NoRow;
    type Hold = Frames;
    type Signal = NoRow;
    type Spawn = NoRow;
    type Own = RoomLoadStep;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Awaited {
    LeaveRoom,
    BuildRoom,
    FetchTiles,
    FetchContents,
    PrefaceReady,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoomLoadStep {
    Await(Awaited),
    LetGoLines,
    LetGoRest,
    ChooseVersion,
    ResetView,
    LayOutCells,
    MapRoom,
    FetchTiles,
    AskMusic,
    SetUp,
    LayColours,
    PlaceActors,
    LaySuitColours,
    PlaceHer,
}

const PASSAGE: [RoomLoadStep; 16] = [
    RoomLoadStep::Await(Awaited::LeaveRoom),
    RoomLoadStep::LetGoLines,
    RoomLoadStep::Await(Awaited::BuildRoom),
    RoomLoadStep::ChooseVersion,
    RoomLoadStep::ResetView,
    RoomLoadStep::LayOutCells,
    RoomLoadStep::MapRoom,
    RoomLoadStep::Await(Awaited::FetchTiles),
    RoomLoadStep::FetchTiles,
    RoomLoadStep::Await(Awaited::FetchContents),
    RoomLoadStep::AskMusic,
    RoomLoadStep::LetGoRest,
    RoomLoadStep::SetUp,
    RoomLoadStep::LayColours,
    RoomLoadStep::PlaceActors,
    RoomLoadStep::LaySuitColours,
];

const START: [RoomLoadStep; 13] = [
    RoomLoadStep::Await(Awaited::PrefaceReady),
    RoomLoadStep::LetGoLines,
    RoomLoadStep::ChooseVersion,
    RoomLoadStep::ResetView,
    RoomLoadStep::LayOutCells,
    RoomLoadStep::MapRoom,
    RoomLoadStep::FetchTiles,
    RoomLoadStep::AskMusic,
    RoomLoadStep::LetGoRest,
    RoomLoadStep::SetUp,
    RoomLoadStep::LayColours,
    RoomLoadStep::PlaceActors,
    RoomLoadStep::LaySuitColours,
];

const FLASHBACK: [RoomLoadStep; 2] = [RoomLoadStep::LayOutCells, RoomLoadStep::PlaceHer];

const fn steps(kind: LoadKind) -> &'static [RoomLoadStep] {
    match kind {
        LoadKind::Passage(_) => &PASSAGE,
        LoadKind::Start(_) => &START,
        LoadKind::Flashback(_) => &FLASHBACK,
    }
}

#[must_use]
pub fn script(kind: LoadKind) -> Program<RoomLoading> {
    Program(
        steps(kind)
            .iter()
            .map(|&step| Step::Family(step))
            .chain([Step::End])
            .collect(),
    )
}
