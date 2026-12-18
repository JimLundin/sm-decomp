#![cfg(test)]

use core::num::Wrapping;
use std::borrow::Cow;

use play::{LoadedPassageRoom, PassageLoadRefusal, PassageLoader, passage_load_handoff};
use render::{Colour, PALETTE_SLOTS, Palette, Palettes};
use rooms::doors::{
    Arrival, ColourGroup, ContentsProgress, Door, Doors, EscapeContext, EscapeRoute, Exports,
    FrameOfPlay, Inputs, ItemVisibility, Passage, PassageWork, Phase, RoomLoadCompletion,
    RoomLoadCompletionRefusal, RoomMusic, Rules, Scene,
};
use serde::Deserialize;
use sound::{
    MusicChange, MusicDelay, MusicHeard, MusicReply, MusicRequest, MusicSet, MusicTrack,
    MusicWaiting,
};
use types::{DoorwayId, Heading, Pair, fixed};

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
    #[serde(rename = "pending")]
    turn_ready: PassageWork,
    doorway: Option<DoorwayCase>,
    loader_receives: Option<DoorwayCase>,
    completion: Option<CompletionCase>,
    loader_calls: usize,
    result: ResultCase,
    placement_music: Option<PlacementMusicCase>,
    contents_after: Option<ContentsAfter>,
}

const REQUESTED: DoorwayId = DoorwayId(5);
const FOREIGN: DoorwayId = DoorwayId(6);
const LOADED_ROOM: LoadedRoom = LoadedRoom("the loaded room");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct LoadedRoom(&'static str);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct LoaderFault;

fn sentinel_music() -> Vec<MusicRequest> {
    vec![MusicRequest {
        change: MusicChange::Track(MusicTrack::new(Cow::Borrowed("sentinel"))),
        delay: MusicDelay::Usual,
    }]
}

fn earlier_music() -> Vec<MusicRequest> {
    vec![MusicRequest {
        change: MusicChange::Set(MusicSet::new(Cow::Borrowed("earlier"))),
        delay: MusicDelay::Usual,
    }]
}

struct Loader<'v> {
    completion: Option<CompletionCase>,
    visits: &'v mut Vec<DoorwayId>,
}

impl PassageLoader for Loader<'_> {
    type Output = LoadedRoom;
    type Refusal = LoaderFault;

    fn load(self, doorway: DoorwayId) -> Result<LoadedPassageRoom<LoadedRoom>, LoaderFault> {
        self.visits.push(doorway);
        let replied = |doorway| {
            Some(RoomLoadCompletion {
                doorway,
                placement_music: sentinel_music(),
            })
        };
        let completion = match self.completion {
            Some(CompletionCase::LoaderRefused) => return Err(LoaderFault),
            Some(CompletionCase::Matching) => replied(doorway),
            Some(CompletionCase::Foreign) => replied(FOREIGN),
            Some(CompletionCase::Missing) | None => None,
        };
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

fn building(doorway: DoorwayId) -> Doors {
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
        pending_music: earlier_music(),
    })
}

fn door_step(turn_ready: PassageWork) -> Exports {
    let reply = MusicReply {
        waiting: MusicWaiting::Ready,
        set: None,
        track: MusicHeard::Silence,
    };
    let room_music = RoomMusic {
        set: None,
        track: None,
    };
    let inputs = Inputs {
        play: FrameOfPlay {
            reached: &[],
            door_cells: &[],
            here_dark: ItemVisibility::Visible,
        },
        turn_ready,
        publishes: true.into(),
        sounds_sent: true.into(),
        timer_running: false.into(),
        doorway: None,
        groups: [ColourGroup::Other; PALETTE_SLOTS],
        music_reply: &reply,
        room_music: &room_music,
        contents: ContentsProgress::Population,
        escape: EscapeContext::NoEscape,
    };
    let scene = Scene {
        her: at(0xEC, 0x194),
        seen: Pair {
            x: Wrapping(0xEC),
            y: Wrapping(0x194),
        },
        camera: at(0, 0x100),
        palettes: Palettes {
            current: Palette([Colour::BLACK; PALETTE_SLOTS]),
            target: Palette([Colour::BLACK; PALETTE_SLOTS]),
        },
    };
    building(REQUESTED).step(scene, &inputs, &Rules::default())
}

fn passage(doors: &Doors) -> &Passage {
    let Doors::Passing(passage) = doors else {
        panic!("expected the door export to stay in its passage");
    };
    passage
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
        ResultCase::LoaderRefused => Err(PassageLoadRefusal::Loader(LoaderFault)),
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
        fold(PassageLoadRefusal::Loader(LoaderFault)),
        CallerFault::Load(LoaderFault)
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
        let mut exports = door_step(row.turn_ready);
        let staged = exports.doors().clone();
        if let Some(case) = row.doorway {
            assert_eq!(
                staged.doorway(),
                Some(doorway(case)),
                "{id}: source doorway"
            );
        }
        let mut visits = Vec::new();
        let loader = Loader {
            completion: row.completion,
            visits: &mut visits,
        };
        let outcome = passage_load_handoff(exports.room_load(), loader);

        assert_eq!(visits.len(), row.loader_calls, "{id}: loader calls");
        let received = row.loader_receives.map(doorway);
        assert!(
            visits.iter().all(|&visit| Some(visit) == received),
            "{id}: the loader received {visits:?}"
        );
        assert_eq!(outcome, expected(row.result), "{id}: result");
        assert!(exports.room_load().is_none(), "{id}: no request remains");

        let after = passage(exports.doors());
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
                passage(&staged).pending_music,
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
                assert_ne!(passage(&staged).contents, ContentsProgress::BeforeSet);
            }
            Some(ContentsAfter::Unchanged) | None => {
                assert_eq!(exports.doors(), &staged, "{id}: the staged doors are kept");
            }
        }
    }
}
