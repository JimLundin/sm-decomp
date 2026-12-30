#![cfg(test)]

use rooms::intro_rooms::state::{CollisionGrid, DemoPad, IntroActor, RoomStart};
use rooms::intro_rooms::{RoomCue, place_samus, show_intro_room};
use serde::Deserialize;
use types::room_cell::{CellKind, RoomCell};
use types::supplies::Selectable;
use types::{Buttons, Position, button};

#[derive(Deserialize)]
#[serde(untagged)]
enum Vector {
    Room(Case<CollisionGrid, Option<Opening>>),
    Placement(Case<Actor, Placement>),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case<State, Input> {
    id: String,
    entries: Vec<String>,
    before: State,
    input: Input,
    after: State,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Opening {
    start: RoomStart,
    content: CollisionGrid,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Placement {
    start: RoomStart,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Actor {
    centre: Position,
    previous: Position,
    selection: Item,
    pad: Pad,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Item {
    Selected(Selectable),
    Empty(NoItem),
}

#[derive(Deserialize)]
enum NoItem {
    None,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pad {
    held: Vec<Control>,
    new: Vec<Control>,
}

#[derive(Deserialize)]
enum Control {
    Left,
    Right,
    B,
    X,
}

fn buttons(controls: &[Control]) -> Buttons {
    controls
        .iter()
        .map(press)
        .fold(Buttons::default(), Buttons::union)
}

const fn press(control: &Control) -> Buttons {
    match control {
        Control::Left => button::LEFT,
        Control::Right => button::RIGHT,
        Control::B => button::RUN,
        Control::X => button::SHOOT,
    }
}

impl Actor {
    fn actor(&self) -> IntroActor {
        IntroActor {
            centre: self.centre,
            previous: self.previous,
            selection: match self.selection {
                Item::Selected(selection) => Some(selection),
                Item::Empty(NoItem::None) => None,
            },
            pad: DemoPad {
                held: buttons(&self.pad.held),
                pressed: buttons(&self.pad.new),
            },
        }
    }
}

fn room_after(
    case: &Case<CollisionGrid, Option<Opening>>,
    show: impl FnOnce(CollisionGrid, RoomCue<'_>) -> CollisionGrid,
) -> CollisionGrid {
    let room = case.before.clone();
    let cue = match &case.input {
        Some(opening) => RoomCue::Opens {
            start: opening.start,
            content: &opening.content,
        },
        None => RoomCue::Continues,
    };
    show(room, cue)
}

fn shown(mut room: CollisionGrid, cue: RoomCue<'_>) -> CollisionGrid {
    show_intro_room(&mut room, cue);
    room
}

fn show_looks_only(room: CollisionGrid, cue: RoomCue<'_>) -> CollisionGrid {
    let kinds: Vec<CellKind> = room.cells.iter().map(|cell| cell.kind).collect();
    let looks = shown(room, cue);
    let cells = looks
        .cells
        .into_iter()
        .enumerate()
        .map(|(index, cell)| RoomCell {
            kind: *kinds.get(index).expect("the cue keeps every cell"),
            ..cell
        })
        .collect();
    CollisionGrid { cells, ..looks }
}

fn vectors() -> vector_file::NonEmpty<Vector> {
    let input = vector_file::read("world-intro-rooms").expect("the vector file reads");
    toml::from_str::<File>(&input)
        .expect("the vector file holds its vectors")
        .vector
}

fn room_vectors(
    vectors: &vector_file::NonEmpty<Vector>,
) -> impl Iterator<Item = &Case<CollisionGrid, Option<Opening>>> {
    vectors.iter().filter_map(|vector| match vector {
        Vector::Room(case) => Some(case),
        Vector::Placement(_) => None,
    })
}

impl Vector {
    fn id(&self) -> &str {
        match self {
            Self::Room(case) => &case.id,
            Self::Placement(case) => &case.id,
        }
    }

    fn entries(&self) -> &[String] {
        match self {
            Self::Room(case) => &case.entries,
            Self::Placement(case) => &case.entries,
        }
    }
}

#[test]
fn every_vector_passes() {
    for vector in vectors() {
        assert_ne!(vector.entries().len(), 0, "{}: cites no entry", vector.id());
        match vector {
            Vector::Room(case) => assert_eq!(room_after(&case, shown), case.after, "{}", case.id),
            Vector::Placement(case) => {
                let mut samus = case.before.actor();
                place_samus(&mut samus, case.input.start);
                assert_eq!(samus, case.after.actor(), "{}", case.id);
            }
        }
    }
}

#[test]
fn a_backed_cell_requires_its_own_mark() {
    let input = vector_file::read("world-intro-rooms").unwrap();
    let missing = input.replacen(", mark = { Number = 1 }", "", 1);
    assert_ne!(missing, input);
    assert_ne!(
        toml::from_str::<File>(&missing).err(),
        None,
        "missing cell mark"
    );
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    vector: vector_file::NonEmpty<Vector>,
}

fn has_mixed_kinds(case: &Case<CollisionGrid, Option<Opening>>) -> bool {
    case.before
        .cells
        .array_windows::<2>()
        .any(|[left, right]| left.kind != right.kind)
}

#[test]
fn some_vector_holds_cells_of_different_kinds() {
    let vectors = vectors();
    let mixed = room_vectors(&vectors).position(has_mixed_kinds);
    assert_ne!(mixed, None, "no vector's cells differ in kind");
}

#[test]
fn a_model_copying_only_looks_fails_the_vectors() {
    let vectors = vectors();
    let caught =
        room_vectors(&vectors).position(|case| room_after(case, show_looks_only) != case.after);
    assert_ne!(
        caught, None,
        "the vectors pass a model that copies only the looks"
    );
}
