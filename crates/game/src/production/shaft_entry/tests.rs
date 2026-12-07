use super::*;
use data::level::{BlockKind, cell};
use types::room_cell::{
    CellKind, DoorMark, DoorPlace, Inside, Mark, MarkMeaning, ReactingMark, RoomCell, SlopeMark,
    TerrainGeometry,
};
use types::{Flip, Look, Picture};

const ESCAPE: Setup = Setup {
    door: DoorRule::ToCeresElevatorShaft,
    room: RoomSetup::CeresHazeDoorShut { top: [2, 1] },
    ridley_beaten: true,
};

#[test]
fn the_escape_setup_closes_four_cells_and_keeps_the_display_settings() {
    let block = RoomCell {
        kind: CellKind::Door,
        look: Look {
            picture: Picture::new(274).unwrap(),
            flip: Flip::Both,
        },
        mark: Mark::Number(19),
    };
    let mut cells = tilemap::RoomCells::new(3, vec![block.clone(); 18]).unwrap();
    let mut entry = State::default();
    entry.view.hud = BgMode(5);
    entry.view.select = Mode7Select(65);
    let invalid = Setup {
        room: RoomSetup::CeresHazeDoorShut { top: [2, 3] },
        ..ESCAPE
    };
    let before = entry.clone();
    let original = cells.clone();
    assert!(entry.fetch(invalid, &mut cells).is_err());
    assert_eq!(entry, before);
    assert_eq!(cells, original);

    entry.fetch(ESCAPE, &mut cells).unwrap();
    assert_eq!(entry.view.hud, BgMode(5));
    assert_eq!(entry.view.transform().select, Mode7Select(65));
    assert_eq!(entry.view.mode(), BgMode::AFFINE);
    assert_eq!(entry.haze, Haze::Red);
    assert_eq!(entry.placement, DoorPlacement::Pending(Pair { x: 2, y: 1 }));
    entry.run_blocks();
    assert_eq!(entry.placement, DoorPlacement::Absent);
    for (index, actual) in cells.cells().iter().enumerate() {
        let sealed = [5, 8, 11, 14].contains(&index);
        let expected = RoomCell {
            kind: if sealed { CellKind::Solid } else { block.kind },
            ..block.clone()
        };
        assert_eq!(*actual, expected);
    }
}

#[test]
fn escape_seals_keep_the_look_and_complete_mark_for_every_cell_kind() {
    let marks = [
        Mark::Number(231),
        Mark::Door(DoorMark {
            door: DoorPlace(51),
            flag: true,
        }),
        Mark::Slope(SlopeMark {
            geometry: TerrainGeometry::Quarters([[true, false], [false, true]]),
            flag: true,
        }),
        Mark::Reach(-40),
        Mark::Reacting(ReactingMark {
            number: 197,
            means: MarkMeaning::Inert,
            inside: Inside::HoldsPlace,
        }),
    ];
    for nybble in 0..16 {
        for mark in &marks {
            let original = RoomCell {
                kind: cell::cell_kind(BlockKind::new(nybble, 0)),
                look: Look {
                    picture: Picture::new(u16::from(nybble)).unwrap(),
                    flip: Flip::Across,
                },
                mark: mark.clone(),
            };
            let mut cells = tilemap::RoomCells::new(3, vec![original.clone(); 18]).unwrap();
            State::default().fetch(ESCAPE, &mut cells).unwrap();
            for (at, cell) in cells.cells().iter().enumerate() {
                let mut expected = original.clone();
                if [5, 8, 11, 14].contains(&at) {
                    expected.kind = CellKind::Solid;
                }
                assert_eq!(*cell, expected);
            }
        }
    }
}
