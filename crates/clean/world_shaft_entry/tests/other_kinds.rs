//! Cells of a kind this domain doesn't name come back exactly as the caller gave them.

#[cfg(test)]
mod other_kinds {
    use std::collections::BTreeMap;

    use types::shaft_entry::{CellKind, CellMark, OtherCellKind, RoomCell};
    use types::{Cell, Flip, Look, Picture};
    use world_shaft_entry::door::{
        CLOSING_PLACEMENT_TOP, FirstBlockScriptTurn, RoomGrid, RoomSetup, ShaftVersion,
        start_room_setup,
    };

    /// A kind no vector names, as the caller encodes it.
    const CONVEYOR: CellKind = CellKind::Other(OtherCellKind(0x0B));

    /// How many cells tall the shaft is during the getaway.
    const ROWS: u16 = 48;

    /// The door's four cells, counted down from its top.
    const DOOR_CELLS: u16 = 4;

    /// Part of the room grid during the getaway: the doorway's x and the x beside it, keyed by x then y.
    struct Grid(BTreeMap<[u16; 2], RoomCell>);

    impl RoomGrid for Grid {
        fn cell(&self, at: Cell) -> RoomCell {
            self.0[&[at.x, at.y]]
        }
    }

    fn cell_of(kind: CellKind, row: u16) -> RoomCell {
        RoomCell {
            kind,
            look: Look {
                picture: Picture::new(row).expect("a picture"),
                flip: Flip::Down,
            },
            mark: CellMark(0x42),
        }
    }

    /// Each cell from top to bottom at the doorway's x and just left of it, all of the unnamed kind.
    fn grid() -> Grid {
        let columns = [CLOSING_PLACEMENT_TOP.x - 1, CLOSING_PLACEMENT_TOP.x];
        Grid(
            columns
                .into_iter()
                .flat_map(|x| (0..ROWS).map(move |y| ([x, y], cell_of(CONVEYOR, y))))
                .collect(),
        )
    }

    fn sealed(grid: &Grid) -> Grid {
        let RoomSetup::Sealed { cells, .. } = start_room_setup(
            ShaftVersion::Escape,
            CLOSING_PLACEMENT_TOP,
            grid,
            FirstBlockScriptTurn::Later,
        ) else {
            panic!("the escape version seals the door");
        };
        let mut after = Grid(grid.0.clone());
        for change in cells {
            after.0.insert([change.at.x, change.at.y], change.cell);
        }
        after
    }

    fn is_door_cell([x, y]: [u16; 2]) -> bool {
        let top = CLOSING_PLACEMENT_TOP;
        x == top.x && y.checked_sub(top.y).is_some_and(|down| down < DOOR_CELLS)
    }

    #[test]
    fn a_cell_of_another_kind_outside_the_door_comes_back_unchanged() {
        let before = grid();
        let after = sealed(&before);
        for (at, cell) in &before.0 {
            if !is_door_cell(*at) {
                assert_eq!(&after.0[at], cell, "{at:?}");
            }
        }
    }

    #[test]
    fn a_door_cell_of_another_kind_turns_solid_and_keeps_the_rest() {
        let before = grid();
        let after = sealed(&before);
        for (at, cell) in before.0.iter().filter(|(at, _)| is_door_cell(**at)) {
            let expected = RoomCell {
                kind: CellKind::Solid,
                ..*cell
            };
            assert_eq!(after.0[at], expected, "{at:?}");
        }
    }

    #[test]
    fn another_kind_survives_saving() {
        let text = toml::to_string(&cell_of(CONVEYOR, 3)).expect("a saved cell");
        let back: RoomCell = toml::from_str(&text).expect("a restored cell");
        assert_eq!(back, cell_of(CONVEYOR, 3));
    }
}
