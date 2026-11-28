//! Every vector of `scenarios/vectors/world-intro-rooms.toml`, run through the model, and the
//! catalogue checked against them.

#[cfg(test)]
mod tests {
    use core::num::Wrapping;
    use std::collections::HashSet;

    use enum_map::EnumMap;
    use serde::Deserialize;
    use types::intro_rooms::{
        BackedCell, CellMark, CollisionGrid, DemoPad, GridSize, IntroActor, IntroRoomContent,
        MarkDetail, RoomBlock, RoomStart,
    };
    use types::save_files::SelectedWeapon;
    use types::{Block, Buttons, Checked, Look, Pair, Picture, Position, Px, button, fixed};
    use world_intro_rooms::catalogue::{BehaviourId, behaviour};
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

    /// A vector's state before or after: the room's fields or Samus's.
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

    /// A letter names a distinct block: its look shows the picture of the letter's code.
    fn block(name: &str) -> RoomBlock {
        let [letter] = name.as_bytes() else {
            panic!("unknown cell {name}")
        };
        assert!(letter.is_ascii_lowercase(), "unknown cell {name}");
        RoomBlock {
            kind: Block::Air,
            look: Look::unflipped(Picture::new(u16::from(*letter)).unwrap()),
        }
    }

    fn mark(name: &str) -> CellMark {
        match name {
            "neutral" => CellMark::Neutral,
            "one" => CellMark::Detailed(MarkDetail(1)),
            "two" => CellMark::Detailed(MarkDetail(2)),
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
                .map(|(c, m)| BackedCell {
                    block: block(c),
                    mark: mark(m),
                })
                .collect(),
        }
    }

    fn position([x, x_fraction, y, y_fraction]: [u16; 4]) -> Position {
        Pair {
            x: fixed(Px::from(Wrapping(x)), x_fraction),
            y: fixed(Px::from(Wrapping(y)), y_fraction),
        }
    }

    fn selection(name: &str) -> SelectedWeapon {
        match name {
            "None" => SelectedWeapon::Nothing,
            "Missiles" => SelectedWeapon::Missiles,
            other => panic!("unknown selection {other}"),
        }
    }

    /// The vectors name the pad's buttons. With the intro's bindings X fires and B runs.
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

    fn all_ids() -> Vec<BehaviourId> {
        EnumMap::<BehaviourId, ()>::default()
            .into_iter()
            .map(|(id, ())| id)
            .collect()
    }

    fn entry(name: &str) -> BehaviourId {
        all_ids()
            .into_iter()
            .find(|id| format!("{id:?}") == name)
            .unwrap_or_else(|| panic!("unknown entry {name}"))
    }

    fn run_room(vector: &Vector) {
        let mut room = grid(&vector.before);
        let content = vector.input.as_ref().map(|input| IntroRoomContent {
            size: size(input.size.expect("input size")),
            cells: input.cells.iter().flatten().map(|c| block(c)).collect(),
        });
        let cue = match (&vector.input, &content) {
            (Some(input), Some(content)) => RoomCue::Opens {
                start: start(&input.start),
                content,
            },
            _ => RoomCue::Continues,
        };
        show_intro_room(&mut room, cue);
        assert_eq!(room, grid(&vector.after), "{}", vector.id);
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
            match entry(name) {
                BehaviourId::ShowIntroRoom => run_room(vector),
                BehaviourId::PlaceSamusInIntroRoom => run_placement(vector),
            }
        }
    }

    #[test]
    fn every_entry_checked_by_vectors_has_one() {
        let exercised: HashSet<String> = vectors()
            .iter()
            .flat_map(|v| v.entries.iter().map(|e| format!("{:?}", entry(e))))
            .collect();
        for id in all_ids() {
            let entry = behaviour(id);
            assert_eq!(entry.id, id);
            if entry.checked == Checked::ByVectors {
                assert!(
                    exercised.contains(&format!("{id:?}")),
                    "{id:?} has no vector"
                );
            }
        }
    }
}
