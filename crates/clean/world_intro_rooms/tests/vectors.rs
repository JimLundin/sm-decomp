#![cfg(test)]

use core::num;

use serde::Deserialize;
use types::intro_rooms::{
    CollisionGrid, DemoPad, GridSize, IntroActor, IntroRoomContent, RoomStart,
};
use types::room_cell::{CellKind, DoorMark, DoorPlace, Mark, RoomCell, StandInWay};
use types::save_files::SelectedWeapon;
use types::{Buttons, Flip, Look, Pair, Picture, Position, Px, button, fixed};
use world_intro_rooms::{RoomCue, place_samus_in_intro_room, show_intro_room};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    vector: Vec<Vector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    source: String,
    entries: Vec<String>,
    before: Side,
    input: Option<Input>,
    after: Side,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Side {
    size: Option<[u16; 2]>,
    cells: Option<Vec<String>>,
    marks: Option<Vec<String>>,
    centre: Option<[u16; 4]>,
    previous: Option<[u16; 4]>,
    selection: Option<String>,
    pad: Option<Pad>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pad {
    held: Vec<String>,
    new: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    start: String,
    size: Option<[u16; 2]>,
    cells: Option<Vec<String>>,
}

fn start(name: &str) -> RoomStart {
    match name {
        "fight" => RoomStart::Fight,
        "discovery" => RoomStart::Discovery,
        other => panic!("unknown start {other}"),
    }
}

const fn size([columns, rows]: [u16; 2]) -> GridSize {
    GridSize { columns, rows }
}

fn cell(name: &str, mark: Mark) -> RoomCell {
    let (kind, picture, flip) = match name {
        "stand-in-look" => (CellKind::StandIn(StandInWay::Across), 31, Flip::Across),
        "spike-look" => (CellKind::Spikes, 32, Flip::Down),
        "grapple-look" => (CellKind::GrappleBlock, 33, Flip::Both),
        _ => return lettered_cell(name, mark),
    };
    RoomCell {
        kind,
        mark,
        look: Look {
            picture: Picture::new(picture).unwrap(),
            flip,
        },
    }
}

fn lettered_cell(name: &str, mark: Mark) -> RoomCell {
    let [letter] = name.as_bytes() else {
        panic!("unknown cell {name}")
    };
    let kind = match letter {
        b'a' | b'h' | b'y' => CellKind::Air,
        b'b' | b'i' | b'z' => CellKind::Solid,
        b'c' | b'p' | b'x' => CellKind::Door,
        b'd' | b'g' | b'q' | b'u' | b'w' => CellKind::PlainAir,
        b'e' | b'r' => CellKind::Spikes,
        b'f' | b's' | b't' => CellKind::AirWithSpikes,
        _ => panic!("unknown cell {name}"),
    };
    RoomCell {
        kind,
        mark,
        look: Look::unflipped(Picture::new(u16::from(*letter)).unwrap()),
    }
}

fn mark(name: &str) -> Mark {
    match name {
        "neutral" => Mark::Number(0),
        "one" => Mark::Number(1),
        "two" => Mark::Number(2),
        "reach-mark" => Mark::Reach(-2),
        "door-mark" => Mark::Door(DoorMark {
            door: DoorPlace::new(5).unwrap(),
            flag: true,
        }),
        other => panic!("unknown mark {other}"),
    }
}

fn grid(side: &Side) -> CollisionGrid {
    let cells = side.cells.as_ref().expect("cells");
    let marks = side.marks.as_ref().expect("marks");
    assert_eq!(cells.len(), marks.len(), "one mark per backed cell");
    CollisionGrid {
        size: size(side.size.expect("size")),
        cells: cells
            .iter()
            .zip(marks)
            .map(|(c, m)| cell(c, mark(m)))
            .collect(),
    }
}

fn position([x, x_fraction, y, y_fraction]: [u16; 4]) -> Position {
    Pair {
        x: fixed(Px::from(num::Wrapping(x)), x_fraction),
        y: fixed(Px::from(num::Wrapping(y)), y_fraction),
    }
}

fn selection(name: &str) -> SelectedWeapon {
    match name {
        "None" => SelectedWeapon::Nothing,
        "Missiles" => SelectedWeapon::Missiles,
        other => panic!("unknown selection {other}"),
    }
}

fn buttons(names: &[String]) -> Buttons {
    Buttons(names.iter().fold(0, |set, name| {
        let one = match name.as_str() {
            "Left" => button::LEFT,
            "Right" => button::RIGHT,
            "B" => button::RUN,
            "X" => button::SHOOT,
            other => panic!("unknown button {other}"),
        };
        set | one.0
    }))
}

fn actor(side: &Side) -> IntroActor {
    let pad = side.pad.as_ref().expect("pad");
    IntroActor {
        centre: position(side.centre.expect("centre")),
        previous: position(side.previous.expect("previous")),
        selection: selection(side.selection.as_deref().expect("selection")),
        pad: DemoPad {
            held: buttons(&pad.held),
            pressed: buttons(&pad.new),
        },
    }
}

const LOADED_MARK: Mark = Mark::Number(3);

fn content(vector: &Vector) -> Option<(RoomStart, IntroRoomContent)> {
    vector.input.as_ref().map(|input| {
        let content = IntroRoomContent {
            grid_size: size(input.size.expect("input size")),
            cells: input
                .cells
                .iter()
                .flatten()
                .map(|c| cell(c, LOADED_MARK))
                .collect(),
        };
        (start(&input.start), content)
    })
}

fn room_after(vector: &Vector, show: fn(&mut CollisionGrid, RoomCue<'_>)) -> CollisionGrid {
    let mut room = grid(&vector.before);
    let opening = content(vector);
    let cue = match &opening {
        Some((start, content)) => RoomCue::Opens {
            start: *start,
            content,
        },
        None => RoomCue::Continues,
    };
    show(&mut room, cue);
    room
}

fn run_room(vector: &Vector) {
    let room = room_after(vector, show_intro_room);
    let expected = grid(&vector.after);
    assert_eq!(room.size, expected.size, "{}: size", vector.id);
    assert_eq!(room.cells.len(), expected.cells.len(), "{}", vector.id);
    for (i, (cell, want)) in room.cells.iter().zip(&expected.cells).enumerate() {
        assert_eq!(cell.kind, want.kind, "{}: kind {i}", vector.id);
        assert_eq!(cell.look, want.look, "{}: look {i}", vector.id);
        assert_eq!(cell.mark, want.mark, "{}: mark {i}", vector.id);
    }
}

fn show_looks_only(room: &mut CollisionGrid, cue: RoomCue<'_>) {
    let kinds: Vec<CellKind> = room.cells.iter().map(|cell| cell.kind).collect();
    show_intro_room(room, cue);
    for (cell, kind) in room.cells.iter_mut().zip(kinds) {
        cell.kind = kind;
    }
}

fn room_vectors(vectors: &[Vector]) -> impl Iterator<Item = &Vector> {
    vectors
        .iter()
        .filter(|v| v.entries.iter().any(|e| e == "ShowIntroRoom"))
}

fn run_placement(vector: &Vector) {
    let input = vector.input.as_ref().expect("input");
    assert!(
        input.size.is_none() && input.cells.is_none(),
        "{}",
        vector.id
    );
    let mut samus = actor(&vector.before);
    place_samus_in_intro_room(&mut samus, start(&input.start));
    assert_eq!(samus, actor(&vector.after), "{}", vector.id);
}

fn vectors() -> Vec<Vector> {
    let text = vector_file::read("world-intro-rooms").unwrap();
    toml::from_str::<File>(&text).unwrap().vector
}

#[test]
fn every_vector_passes() {
    let vectors = vectors();
    assert!(!vectors.is_empty());
    for vector in &vectors {
        assert!(
            ["constructed", "oracle"].contains(&vector.source.as_str()),
            "{}: unknown source {}",
            vector.id,
            vector.source
        );
        let [name] = vector.entries.as_slice() else {
            panic!("{}: one entry per vector", vector.id)
        };
        match name.as_str() {
            "ShowIntroRoom" => run_room(vector),
            "PlaceSamusInIntroRoom" => run_placement(vector),
            other => panic!("unknown entry {other}"),
        }
    }
}

#[test]
fn some_vector_holds_cells_of_different_kinds() {
    let vectors = vectors();
    let mixed = room_vectors(&vectors).any(|vector| {
        let cells = grid(&vector.before).cells;
        cells.iter().any(|cell| cell.kind != cells[0].kind)
    });
    assert!(mixed, "no vector's cells differ in kind");
}

#[test]
fn a_model_copying_only_looks_fails_the_vectors() {
    let vectors = vectors();
    let caught = room_vectors(&vectors)
        .any(|vector| room_after(vector, show_looks_only) != grid(&vector.after));
    assert!(
        caught,
        "the vectors pass a model that copies only the looks"
    );
}
