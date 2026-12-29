#![cfg(test)]

mod passage_fixture;

use core::num::Wrapping;
use std::borrow::Cow;
use std::sync::mpsc::{Sender, channel};

use play::{LoadedPassageRoom, PassageLoadRefusal, passage_load_handoff};
use rooms::doors::{
    Arrival, ContentsProgress, Door, Doors, EscapeRoute, Exports, ItemVisibility, Passage,
    PassagePublication, PassageWork, Phase, RoomLoadCompletion, RoomLoadCompletionRefusal, Rules,
    Scene,
};
use serde::Deserialize;
use sound::{MusicChange, MusicRequest, MusicSet, MusicTrack};
use types::{DoorwayId, Heading, Pair, fixed};

use crate::passage_fixture::{dark_palettes, quiet_passage_inputs};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    load_handoff: Vec<LoadHandoffVector>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum DoorwayCase {
    Requested,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum CompletionCase {
    Matching,
    Missing,
    Foreign,
    LoaderRefused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum ResultCase {
    NoLoad,
    Released,
    MissingCompletion,
    OtherDoorway,
    LoaderRefused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum PlacementMusicCase {
    Sentinel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum ContentsAfter {
    BeforeSet,
    Unchanged,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LoadHandoffVector {
    id: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    #[serde(rename = "source")]
    _source: String,
    turn_ready: PassageWork,
    doorway: Option<DoorwayCase>,
    loader_receives: Option<DoorwayCase>,
    completion: Option<CompletionCase>,
    loader_calls: usize,
    result: ResultCase,
    placement_music: Option<PlacementMusicCase>,
    contents_after: Option<ContentsAfter>,
    pending_before: u16,
    offered_draws: Option<u16>,
    pending_after: u16,
}

const REQUESTED: DoorwayId = DoorwayId(5);
const FOREIGN: DoorwayId = DoorwayId(6);
const LOADED_ROOM: LoadedRoom = LoadedRoom::Loaded;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LoadedRoom {
    Loaded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LoaderFault {
    Refused,
}

fn sentinel_music() -> [MusicRequest; 1] {
    [MusicRequest::usual(MusicChange::Track(MusicTrack::new(
        Cow::Borrowed("sentinel"),
    )))]
}

fn earlier_music() -> [MusicRequest; 1] {
    [MusicRequest::usual(MusicChange::Set(MusicSet::new(
        Cow::Borrowed("earlier"),
    )))]
}

struct Loader {
    completion: Option<CompletionCase>,
    offered_draws: Option<u16>,
    visits: Sender<DoorwayId>,
}

impl Loader {
    fn load(self, doorway: DoorwayId) -> Result<LoadedPassageRoom<LoadedRoom>, LoaderFault> {
        self.visits
            .send(doorway)
            .expect("expected the row runner to hold the loader visits");
        let replied = |target| {
            Some(RoomLoadCompletion {
                doorway: target,
                placement_music: Vec::from(sentinel_music()),
                pending_draws: self.offered_draws.expect("the completion's pending draws"),
            })
        };
        let completion = match self.completion {
            Some(CompletionCase::LoaderRefused) => Err(LoaderFault::Refused),
            Some(CompletionCase::Matching) => Ok(replied(doorway)),
            Some(CompletionCase::Foreign) => Ok(replied(FOREIGN)),
            Some(CompletionCase::Missing) | None => Ok(None),
        }?;
        Ok(LoadedPassageRoom {
            output: LOADED_ROOM,
            completion,
        })
    }
}

fn vectors() -> Vec<LoadHandoffVector> {
    let text = vector_file::read("passage-load-handoff").expect("expected the load vectors");
    let file: VectorFile = toml::from_str(&text).expect("expected the vectors to parse");
    file.load_handoff
}

fn at(x: u16, y: u16) -> types::Position {
    Pair {
        x: fixed(Wrapping(x), 0),
        y: fixed(Wrapping(y), 0),
    }
}

fn building(doorway: DoorwayId, pending_draws: u16) -> Doors {
    Doors::Passing(Passage {
        phase: Phase::BUILDING,
        door: Door {
            doorway,
            items_dark: ItemVisibility::Visible,
        },
        arrival: Some(Arrival {
            way: Heading::Right,
            view: Pair {
                x: Wrapping(0x100),
                y: Wrapping(0),
            },
            speed: None,
            spawn: None,
            escape_route: EscapeRoute::FallingTilesToElevator,
        }),
        slide_frames: 0,
        contents: ContentsProgress::Population,
        pending_music: Vec::from(earlier_music()),
        pending_draws,
    })
}

fn door_step(turn_ready: PassageWork, pending_draws: u16) -> Exports {
    let inputs = quiet_passage_inputs(
        turn_ready,
        PassagePublication::Publishes,
        ContentsProgress::Population,
    );
    let scene = Scene {
        her: at(0xEC, 0x194),
        seen: Pair {
            x: Wrapping(0xEC),
            y: Wrapping(0x194),
        },
        camera: at(0, 0x100),
        palettes: dark_palettes(),
    };
    building(REQUESTED, pending_draws).step(scene, &inputs, &Rules::default())
}

fn passage(doors: &Doors) -> &Passage {
    let passing = match doors {
        Doors::Passing(passage) => Some(passage),
        Doors::Play => None,
    };
    passing.expect("expected the door export to stay in its passage")
}

fn expected(result: ResultCase) -> Result<Option<LoadedRoom>, PassageLoadRefusal<LoaderFault>> {
    match result {
        ResultCase::NoLoad => Ok(None),
        ResultCase::Released => Ok(Some(LOADED_ROOM)),
        ResultCase::MissingCompletion => Err(PassageLoadRefusal::Rooms(
            RoomLoadCompletionRefusal::Missing,
        )),
        ResultCase::OtherDoorway => Err(PassageLoadRefusal::Rooms(
            RoomLoadCompletionRefusal::OtherDoorway {
                asked: REQUESTED,
                completed: FOREIGN,
            },
        )),
        ResultCase::LoaderRefused => Err(PassageLoadRefusal::Loader(LoaderFault::Refused)),
    }
}

const fn doorway(case: DoorwayCase) -> DoorwayId {
    match case {
        DoorwayCase::Requested => REQUESTED,
    }
}

#[test]
fn the_fixture_tells_the_completion_music_from_the_staged_music() {
    assert_ne!(sentinel_music(), earlier_music());
    assert_ne!(REQUESTED, FOREIGN);
}

#[derive(Debug, PartialEq, Eq)]
enum CallerFault {
    Load(LoaderFault),
    Completion(RoomLoadCompletionRefusal),
}

#[test]
fn a_refusal_folds_into_the_callers_own_variants() {
    let foreign = RoomLoadCompletionRefusal::OtherDoorway {
        asked: REQUESTED,
        completed: FOREIGN,
    };
    let fold = |refusal: PassageLoadRefusal<LoaderFault>| {
        refusal.fold(CallerFault::Load, CallerFault::Completion)
    };
    assert_eq!(
        fold(PassageLoadRefusal::Loader(LoaderFault::Refused)),
        CallerFault::Load(LoaderFault::Refused)
    );
    assert_eq!(
        fold(PassageLoadRefusal::Rooms(
            RoomLoadCompletionRefusal::Missing
        )),
        CallerFault::Completion(RoomLoadCompletionRefusal::Missing)
    );
    assert_eq!(
        fold(PassageLoadRefusal::Rooms(foreign)),
        CallerFault::Completion(foreign)
    );
}

#[test]
fn each_door_export_hands_its_load_to_the_requesting_doorway() {
    for row in vectors() {
        let id = &row.id;
        let mut exports = door_step(row.turn_ready, row.pending_before);
        let staged = exports.doors().clone();
        check_staged(&row, &staged);
        let (visited, visits_seen) = channel();
        let loader = Loader {
            completion: row.completion,
            offered_draws: row.offered_draws,
            visits: visited,
        };
        let outcome = passage_load_handoff(exports.room_load(), |doorway| loader.load(doorway));
        let visits: Vec<DoorwayId> = visits_seen.try_iter().collect();

        assert_eq!(visits.len(), row.loader_calls, "{id}: loader calls");
        let received = row.loader_receives.map(doorway);
        assert_eq!(
            visits.iter().find(|&&visit| Some(visit) != received),
            None,
            "{id}: the loader received {visits:?}"
        );
        assert_eq!(outcome, expected(row.result), "{id}: result");
        assert_eq!(
            exports.room_load().map(|load| load.doorway()),
            None,
            "{id}: no request remains"
        );

        check_after(&row, exports.doors(), &staged);
    }
}

fn check_staged(row: &LoadHandoffVector, staged: &Doors) {
    let id = &row.id;
    assert_eq!(
        passage(staged).pending_draws,
        row.pending_before,
        "{id}: staged draws"
    );
    if let Some(case) = row.doorway {
        assert_eq!(
            staged.doorway(),
            Some(doorway(case)),
            "{id}: source doorway"
        );
    }
}

fn check_after(row: &LoadHandoffVector, doors: &Doors, staged: &Doors) {
    let id = &row.id;
    let after = passage(doors);
    assert_eq!(
        after.pending_draws, row.pending_after,
        "{id}: pending draws"
    );
    match row.placement_music {
        Some(PlacementMusicCase::Sentinel) => {
            assert_eq!(
                after.pending_music,
                sentinel_music(),
                "{id}: placement music"
            );
        }
        None => assert_eq!(
            after.pending_music,
            passage(staged).pending_music,
            "{id}: placement music kept"
        ),
    }
    match row.contents_after {
        Some(ContentsAfter::BeforeSet) => {
            assert_eq!(
                after.contents,
                ContentsProgress::BeforeSet,
                "{id}: contents"
            );
            assert_ne!(passage(staged).contents, ContentsProgress::BeforeSet);
        }
        Some(ContentsAfter::Unchanged) | None => {
            assert_eq!(doors, staged, "{id}: the staged doors are kept");
        }
    }
}
