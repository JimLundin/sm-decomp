//! The room's cells and content saved and loaded: what loads is what was saved, and a saved form
//! the constructors would refuse (cells that are no whole rows, a depth past 31, a count of
//! frames outside 1 to 32,767) fails to load.

#![cfg(test)]

use std::collections::BTreeMap;
use std::fmt::Debug;

use enum_map::enum_map;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use types::room_cell::{
    CellKind, DoorMark, DoorPlace, Inside, Mark, MarkMeaning, ReactingBody, ReactingKind,
    ReactingMark, ReactionName, ReactsTo, RoomCell, SHAPE_COUNT, StandInWay,
};
use types::{Family, Look, Pair, Picture, SlopeFactor};
use world_blocks::{
    Becomes, Direction, DoorLeads, Frames, MOST_FRAMES, PatternCell, PatternLine, Reaction,
    RoomCells, RoomContent, SlopeShape, SlopeShapes, SoundRequest, Step, SurfaceDepth,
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
    let show = Step::Show {
        pattern: vec![PatternLine {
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
        frames: frames(MOST_FRAMES),
    };
    let sound = Step::Sound(SoundRequest {
        sound: "crumble".into(),
        queue_limit: 6,
    });
    Reaction {
        family: Family::Bomb,
        whole_look: Picture::new(0x052),
        first_wait: frames(4),
        scripts: enum_map! {
            types::Script::Broken => vec![sound.clone(), show.clone(), Step::Regrow, Step::End],
            types::Script::Revealed => vec![show.clone(), Step::End],
            types::Script::Touched => Vec::new(),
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

#[test]
fn a_count_of_frames_loads_only_through_its_check() {
    let most = Frames::new(MOST_FRAMES).expect("the most frames");
    assert_eq!(round_trip(most), most);
    assert_eq!(round_trip(Frames::ONE), Frames::ONE);
    assert!(!loads::<Frames>("value = 0"));
    assert!(!loads::<Frames>("value = 32768"));
}
