#![cfg(test)]

use rooms::intro_rooms::state::{CollisionGrid, DemoPad, IntroActor, RoomStart};
use rooms::intro_rooms::{RoomCue, place_samus, show_intro_room};
use serde::Deserialize;
use types::supplies::Selectable;
use types::{Buttons, Position, button};

#[derive(Deserialize)]
#[serde(untagged)]
enum Vector {
    Room(Case<CollisionGrid, Option<Opening>, Show>),
    Placement(Case<Actor, Placement, Place>),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case<State, Input, Entry> {
    id: String,
    #[serde(rename = "source")]
    _source: Source,
    #[serde(rename = "entries")]
    _entries: [Entry; 1],
    before: State,
    input: Input,
    after: State,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Source {
    Constructed,
    Oracle,
}

#[derive(Deserialize)]
enum Show {
    ShowIntroRoom,
}

#[derive(Deserialize)]
enum Place {
    PlaceSamusInIntroRoom,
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
    case: &Case<CollisionGrid, Option<Opening>, Show>,
    show: impl FnOnce(&mut CollisionGrid, RoomCue<'_>),
) -> CollisionGrid {
    let mut room = case.before.clone();
    let cue = match &case.input {
        Some(opening) => RoomCue::Opens {
            start: opening.start,
            content: &opening.content,
        },
        None => RoomCue::Continues,
    };
    show(&mut room, cue);
    room
}

fn show_looks_only(room: &mut CollisionGrid, cue: RoomCue<'_>) {
    let original = room.clone();
    show_intro_room(room, cue);
    for (index, cell) in room.cells.iter_mut().enumerate() {
        cell.kind = original
            .cells
            .get(index)
            .expect("the cue keeps every cell")
            .kind;
    }
}

fn vectors() -> vector_file::NonEmpty<Vector> {
    vector_file::load_vectors("world-intro-rooms").expect("the vector file reads")
}

fn room_vectors(
    vectors: &vector_file::NonEmpty<Vector>,
) -> Vec<&Case<CollisionGrid, Option<Opening>, Show>> {
    vectors
        .iter()
        .filter_map(|vector| match vector {
            Vector::Room(case) => Some(case),
            Vector::Placement(_) => None,
        })
        .collect()
}

#[test]
fn every_vector_passes() {
    for vector in vectors() {
        match vector {
            Vector::Room(case) => assert_eq!(
                room_after(&case, show_intro_room),
                case.after,
                "{}",
                case.id
            ),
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
struct File {
    #[serde(rename = "vector")]
    _cases: vector_file::NonEmpty<Vector>,
}

fn has_mixed_kinds(case: &Case<CollisionGrid, Option<Opening>, Show>) -> bool {
    case.before
        .cells
        .array_windows::<2>()
        .any(|[left, right]| left.kind != right.kind)
}

#[test]
fn some_vector_holds_cells_of_different_kinds() {
    let vectors = vectors();
    let mixed = room_vectors(&vectors).into_iter().position(has_mixed_kinds);
    assert_ne!(mixed, None, "no vector's cells differ in kind");
}

#[test]
fn a_model_copying_only_looks_fails_the_vectors() {
    let vectors = vectors();
    let caught = room_vectors(&vectors)
        .into_iter()
        .position(|case| room_after(case, show_looks_only) != case.after);
    assert_ne!(
        caught, None,
        "the vectors pass a model that copies only the looks"
    );
}
