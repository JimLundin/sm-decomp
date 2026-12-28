#![cfg(test)]

use rooms::shaft_entry::door::{CLOSING_PLACEMENT_TOP, RoomSetup, ShaftVersion, start_room_setup};
use rooms::shaft_entry::state::DoorPlacement;
use tilemap::RoomCells;
use types::room_cell::{CellKind, Mark, RoomCell, StandInWay};
use types::{Cell, Flip, Look, Pair, Picture};

const ACROSS: CellKind = CellKind::StandIn(StandInWay::Across);

const COLUMNS: u8 = 16;

const ROWS: u16 = 48;

const DOOR_CELLS: u16 = 4;

fn cell_of(kind: CellKind, row: u16) -> RoomCell {
    RoomCell {
        kind,
        look: Look {
            picture: Picture::new(row).expect("a picture"),
            flip: Flip::Down,
        },
        mark: Mark::Reach(-2),
    }
}

fn grid() -> RoomCells {
    let cells = (0..ROWS)
        .flat_map(|y| (0..COLUMNS).map(move |_| cell_of(ACROSS, y)))
        .collect();
    RoomCells::new(COLUMNS, cells).expect("a shaft's cells")
}

fn sealed(grid: &RoomCells) -> RoomCells {
    let mut after = grid.clone();
    let setup = start_room_setup(ShaftVersion::Escape, CLOSING_PLACEMENT_TOP, &mut after);
    assert_eq!(
        setup,
        Some(RoomSetup::Sealed(DoorPlacement::Pending(
            CLOSING_PLACEMENT_TOP
        ))),
        "the escape version seals the door"
    );
    after
}

fn each_cell(grid: &RoomCells) -> impl Iterator<Item = (Cell, &RoomCell)> {
    (0..ROWS)
        .flat_map(|y| (0..u16::from(COLUMNS)).map(move |x| Pair { x, y }))
        .map(|at| (at, grid.get(at).expect("a cell of the shaft")))
}

fn is_door_cell(Pair { x, y }: Cell) -> bool {
    let top = CLOSING_PLACEMENT_TOP;
    x == top.x && matches!(y.checked_sub(top.y), Some(down) if down < DOOR_CELLS)
}

#[test]
fn a_cell_of_another_kind_outside_the_door_comes_back_unchanged() {
    let before = grid();
    let after = sealed(&before);
    for (at, cell) in each_cell(&before) {
        if !is_door_cell(at) {
            assert_eq!(after.get(at), Some(cell), "{at:?}");
        }
    }
}

#[test]
fn a_door_cell_of_another_kind_turns_solid_and_keeps_the_rest() {
    let before = grid();
    let after = sealed(&before);
    for (at, cell) in each_cell(&before).filter(|&(at, _)| is_door_cell(at)) {
        let expected = RoomCell {
            kind: CellKind::Solid,
            ..cell.clone()
        };
        assert_eq!(after.get(at), Some(&expected), "{at:?}");
    }
}

#[test]
fn another_kind_survives_saving() {
    let cell = cell_of(ACROSS, 3);
    let text = toml::to_string(&cell).expect("a saved cell");
    let back: RoomCell = toml::from_str(&text).expect("a restored cell");
    assert_eq!(back, cell);
}
