use super::*;

#[test]
fn the_escape_setup_closes_four_cells_and_keeps_the_display_settings() {
    let block = Block::new(0x9d12, 19);
    let mut entry = State {
        width: 3,
        cells: vec![block; 18],
        ..State::default()
    };
    entry.view.hud = BgMode(5);
    entry.view.select = Mode7Select(65);
    let setup = Setup {
        door: DoorRule::ToCeresElevatorShaft,
        room: RoomSetup::CeresHazeDoorShut { top: [2, 1] },
        ridley_beaten: true,
    };
    let invalid = Setup {
        room: RoomSetup::CeresHazeDoorShut { top: [2, 3] },
        ..setup
    };
    let before = entry.clone();
    assert!(entry.fetch(invalid).is_err());
    assert_eq!(entry, before);
    let closed = entry.fetch(setup).unwrap();
    assert_eq!(closed.len(), 4);
    assert_eq!(entry.view.hud, BgMode(5));
    assert_eq!(entry.view.transform().select, Mode7Select(65));
    assert_eq!(entry.view.mode(), BgMode::AFFINE);
    assert_eq!(entry.haze, Haze::Red);
    assert_eq!(
        entry.placement.0,
        DoorPlacement::Pending(Pair { x: 2, y: 1 })
    );
    entry.run_blocks();
    assert_eq!(entry.placement.0, DoorPlacement::Absent);
    for (index, actual) in entry.cells.iter().enumerate() {
        assert_eq!(actual.tile, block.tile);
        let sealed = [5, 8, 11, 14].contains(&index);
        assert_eq!(
            actual.kind,
            if sealed {
                BlockKind::Solid(data::level::Bts(19))
            } else {
                block.kind
            }
        );
    }
}

#[test]
fn the_pins_hold() {
    assert_eq!(canonical::model::pin_holds::<ViewPin>(), Ok(()));
    assert_eq!(canonical::model::pin_holds::<PlacementPin>(), Ok(()));
}
