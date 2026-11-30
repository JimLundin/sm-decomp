//! The room's cells, its content and the state's parts saved and loaded: what loads is what was
//! saved, and a saved form the constructors would refuse (cells that are no whole rows, a depth
//! past 31, a hold of 0 frames, a room of no screens or more than 50, a place
//! past 39, places other than 40, screens' kinds other than 50) fails to load. A state reached by
//! each of the spec's vectors round-trips in `tests/vectors.rs`.

#![cfg(test)]

use std::collections::BTreeMap;
use std::fmt::Debug;

use enum_map::enum_map;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use types::program::{At, Cursor, Frames, Program, Step, StepIndex, Times};
use types::room_cell::{
    CellKind, DoorMark, DoorPlace, Inside, Mark, MarkMeaning, ReactingBody, ReactingKind,
    ReactingMark, ReactionName, ReactsTo, RoomCell, SHAPE_COUNT, ShapeNumber, StandInWay,
};
use types::{Cell, ScreenKind, Script};
use types::{Family, Look, Pair, Picture, SlopeFactor};
use world_blocks::{
    Becomes, Blocks, Direction, DoorLeads, OwnStep, PLACE_COUNT, PatternCell, PatternLine, Place,
    PlaceNumber, Places, Reaction, RoomCells, RoomContent, Running, SCREEN_COUNT, ScreenChange,
    Screens, ScreensSize, ScrollReaction, SlopeShape, SlopeShapes, SoundRequest, State,
    SurfaceDepth, Touched,
};

/// A saved value, held in a table as a saved file holds it.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved<T> {
    value: T,
}

/// `value` saved, then loaded back.
fn round_trip<T: Serialize + DeserializeOwned + Debug + PartialEq>(value: T) -> T {
    let text = toml::to_string(&Saved { value }).expect("the value saves");
    toml::from_str::<Saved<T>>(&text)
        .expect("a saved value loads")
        .value
}

/// Whether `text`, a saved table, loads as a `T`.
fn loads<T: DeserializeOwned>(text: &str) -> bool {
    toml::from_str::<Saved<T>>(text).is_ok()
}

/// A plain cell of the room, showing `picture`.
fn solid(picture: u16) -> RoomCell {
    RoomCell {
        kind: CellKind::Solid,
        mark: Mark::Number(0),
        look: Look::unflipped(Picture::new(picture).expect("a picture of the tileset")),
    }
}

/// A room two cells across and two down, of four kinds of cell and mark.
fn room_cells() -> RoomCells {
    let bomb_block = RoomCell {
        kind: CellKind::Reacting(ReactingKind {
            reacts_to: ReactsTo::Bombs,
            body: ReactingBody::Block,
        }),
        mark: Mark::Reacting(ReactingMark {
            number: 3,
            means: MarkMeaning::Reaction(ReactionName("bomb".into())),
            inside: Inside::HoldsNoPlace,
        }),
        look: Look::unflipped(Picture::new(0x0A2).expect("a picture of the tileset")),
    };
    let door = RoomCell {
        kind: CellKind::Door,
        mark: Mark::Door(DoorMark {
            door: DoorPlace::new(1).expect("a door's place"),
            flag: true,
        }),
        look: Look::default(),
    };
    let stand_in = RoomCell {
        kind: CellKind::StandIn(StandInWay::Down),
        mark: Mark::Reach(-1),
        look: Look::default(),
    };
    RoomCells::new(2, vec![solid(0x312), bomb_block, door, stand_in]).expect("two whole rows")
}

/// A reaction whose scripts hold each kind of step.
fn reaction() -> Reaction {
    let frames = |count| Frames::new(count).expect("frames the spec allows");
    let show: Step<Blocks> = Step::Show {
        shows: vec![PatternLine {
            offset: Pair { x: -1, y: 0 },
            direction: Direction::Across,
            cells: vec![
                PatternCell {
                    becomes: Becomes::Air,
                    look: Look::default(),
                },
                PatternCell {
                    becomes: Becomes::Block(ReactsTo::Shots),
                    look: Look::default(),
                },
                PatternCell {
                    becomes: Becomes::StandIn(StandInWay::Across),
                    look: Look::default(),
                },
            ],
        }],
        hold: frames(u16::MAX),
    };
    let sound = Step::Signal(SoundRequest {
        sound: "crumble".into(),
        queue_limit: 6,
    });
    Reaction {
        family: Family::Bomb,
        whole_look: Picture::new(0x052),
        first_wait: frames(4),
        scripts: enum_map! {
            types::Script::Broken => Program(vec![
                sound.clone(),
                show.clone(),
                Step::Family(OwnStep::Regrow),
                Step::End,
            ]),
            types::Script::Revealed => Program(vec![show.clone(), Step::End]),
            types::Script::Touched => Program(Vec::new()),
        },
    }
}

/// The room's content: one reaction, two doors, and its slope shapes with a surface among them.
fn room_content() -> RoomContent {
    let mut shapes = [SlopeShape::Square([[true, false], [true, true]]); SHAPE_COUNT];
    shapes[1] = SlopeShape::Surface {
        depths: core::array::from_fn(|column| {
            SurfaceDepth::new(u8::try_from(column).expect("16 columns")).expect("a depth")
        }),
        factor: SlopeFactor(0x100),
    };
    RoomContent {
        reactions: BTreeMap::from([(ReactionName("bomb".into()), reaction())]),
        doors: vec![DoorLeads::ToAnotherRoom, DoorLeads::Nowhere],
        slopes: SlopeShapes(shapes),
    }
}

#[test]
fn room_cells_round_trip() {
    let cells = room_cells();
    assert_eq!(round_trip(cells.clone()), cells);
}

#[test]
fn room_content_round_trips() {
    let content = room_content();
    assert_eq!(round_trip(content.clone()), content);
}

/// The saved form of `count` solid cells, `width` to a row.
fn saved_room(width: u8, count: usize) -> String {
    let cell =
        r#"{ kind = "Solid", mark = { Number = 0 }, look = { picture = 0, flip = "None" } }"#;
    let cells = vec![cell; count].join(", ");
    format!("value = {{ width = {width}, cells = [{cells}] }}")
}

#[test]
fn room_cells_load_only_through_their_size_check() {
    assert!(loads::<RoomCells>(&saved_room(2, 4)));
    assert!(!loads::<RoomCells>(&saved_room(2, 3)), "no whole rows");
    assert!(!loads::<RoomCells>(&saved_room(0, 0)), "no cells across");
    assert!(!loads::<RoomCells>(&saved_room(1, 0)), "no cells");
    assert!(
        !loads::<RoomCells>(&saved_room(255, 12_810)),
        "past 12,800 cells"
    );
}

#[test]
fn a_surface_depth_loads_only_through_its_check() {
    let deepest = SurfaceDepth::new(31).expect("the deepest a column may be");
    assert_eq!(round_trip(deepest), deepest);
    assert!(loads::<SurfaceDepth>("value = 31"));
    assert!(!loads::<SurfaceDepth>("value = 32"));
}

/// `value`'s saved table.
fn saved<T: Serialize>(value: T) -> String {
    toml::to_string(&Saved { value }).expect("the value saves")
}

#[test]
fn the_index_of_a_doors_mark_saves_as_its_number_and_loads_only_as_0_to_127() {
    let highest = DoorPlace::new(127).expect("place 127, the highest a mark can name");
    assert_eq!(saved(highest).trim(), "value = 127");
    assert_eq!(round_trip(highest), highest);
    assert!(loads::<DoorPlace>("value = 0"));
    assert!(!loads::<DoorPlace>("value = 128"));
    assert!(!loads::<DoorPlace>("value = 256"), "past a byte");
}

#[test]
fn a_shape_number_saves_as_its_number_and_loads_only_as_0_to_31() {
    assert_eq!(saved(ShapeNumber::LAST).trim(), "value = 31");
    assert_eq!(round_trip(ShapeNumber::LAST), ShapeNumber::LAST);
    assert!(loads::<ShapeNumber>("value = 0"));
    assert!(!loads::<ShapeNumber>("value = 32"));
    assert!(!loads::<ShapeNumber>("value = 256"), "past a byte");
}

#[test]
fn a_hold_loads_only_as_1_to_65535_frames() {
    let most = Frames::new(u16::MAX).expect("the longest hold");
    assert_eq!(round_trip(most), most);
    assert_eq!(round_trip(Frames::ONE), Frames::ONE);
    assert!(loads::<Frames>("value = 32768"), "past the content's bound");
    assert!(!loads::<Frames>("value = 0"));
    assert!(!loads::<Frames>("value = 65536"));
}

#[test]
fn a_repeat_count_loads_only_as_1_to_65535_times() {
    let most = Times::new(u16::MAX).expect("the most times");
    assert_eq!(round_trip(most), most);
    assert!(!loads::<Times>("value = 0"));
    assert!(!loads::<Times>("value = 65536"));
}

/// Places of every kind: a running reaction, a touched scroll reaction, another part's reaction
/// and a hold until the run, the rest free.
fn places() -> Places {
    let mut places = Places::default();
    places.0[39] = Place::Running(Running {
        reaction: ReactionName("bomb".into()),
        script: Script::Broken,
        grows_back_as: Some(ReactingKind {
            reacts_to: ReactsTo::Bombs,
            body: ReactingBody::Block,
        }),
        cell: Cell { x: 0, y: 0 },
        cursor: Cursor {
            at: At::On(StepIndex(1)),
            hold: Frames::new(4).expect("frames the spec allows"),
            counter: Times::new(2),
        },
    });
    places.0[38] = Place::Scroll(ScrollReaction {
        cell: Cell { x: 1, y: 1 },
        changes: vec![ScreenChange {
            screen: Pair { x: 1, y: 0 },
            becomes: ScreenKind::Open,
        }],
        touched: Touched::Yes,
    });
    places.0[37] = Place::OtherPart;
    places.0[36] = Place::HeldUntilRun;
    places
}

/// A room two screens across and one down, among 50 screens of three kinds.
fn screens() -> Screens {
    let mut kinds = [ScreenKind::Closed; SCREEN_COUNT];
    kinds[1] = ScreenKind::Open;
    kinds[2] = ScreenKind::Short;
    Screens {
        size: ScreensSize::new(2, 1).expect("a room of two screens"),
        kinds,
    }
}

#[test]
fn a_state_round_trips() {
    let state = State {
        cells: room_cells(),
        places: places(),
        screens: screens(),
    };
    assert_eq!(round_trip(state.clone()), state);
}

#[test]
fn a_room_size_in_screens_loads_only_through_its_check() {
    let largest = ScreensSize::new(5, 10).expect("50 screens");
    assert_eq!(round_trip(largest), largest);
    assert!(loads::<ScreensSize>("value = { across = 50, down = 1 }"));
    assert!(!loads::<ScreensSize>("value = { across = 0, down = 1 }"));
    assert!(!loads::<ScreensSize>("value = { across = 1, down = 0 }"));
    assert!(!loads::<ScreensSize>("value = { across = 17, down = 3 }"));
}

#[test]
fn a_place_number_loads_only_through_its_check() {
    let last = PlaceNumber::new(PLACE_COUNT - 1).expect("the highest place");
    assert_eq!(round_trip(last), last);
    assert!(loads::<PlaceNumber>("value = 0"));
    assert!(!loads::<PlaceNumber>("value = 40"));
}

/// The saved form of `count` free places.
fn saved_places(count: usize) -> String {
    format!("value = [{}]", vec![r#""Free""#; count].join(", "))
}

#[test]
fn the_places_load_only_as_40() {
    assert!(loads::<Places>(&saved_places(PLACE_COUNT)));
    assert!(!loads::<Places>(&saved_places(PLACE_COUNT - 1)));
    assert!(!loads::<Places>(&saved_places(PLACE_COUNT + 1)));
}

/// The saved form of a room one screen across and down, among `count` closed screens.
fn saved_screens(count: usize) -> String {
    let kinds = vec![r#""Closed""#; count].join(", ");
    format!("value = {{ size = {{ across = 1, down = 1 }}, kinds = [{kinds}] }}")
}

#[test]
fn the_screens_load_only_as_50() {
    assert!(loads::<Screens>(&saved_screens(SCREEN_COUNT)));
    assert!(!loads::<Screens>(&saved_screens(SCREEN_COUNT - 1)));
    assert!(!loads::<Screens>(&saved_screens(SCREEN_COUNT + 1)));
    let no_room = saved_screens(SCREEN_COUNT).replace("across = 1", "across = 0");
    assert!(!loads::<Screens>(&no_room), "a room of no screens");
}
