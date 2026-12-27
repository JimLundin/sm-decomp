use super::{Mark, ShapeNumber, Slope, State, live_grid};
use types::room_cell::{CellKind, RoomCell, RoomMarkFlag, TerrainGeometry};

#[test]
fn shaft_grid_projection_checks_the_resolved_mark_even_after_a_seal() {
    use types::Quarter::{Open, Solid};
    let geometry = [[Solid, Open], [Open, Open]];
    let slopes =
        tilemap::SlopeShapes([(ShapeNumber(4), tilemap::SlopeShape::Square(geometry))].into());
    let source = Slope {
        shape: 4,
        bit5: types::room_cell::RoomMarkFlag::Set,
        x_flip: data::level::AxisFlip::Reversed,
        y_flip: data::level::AxisFlip::Normal,
    };
    let state = State {
        packed_slopes: tilemap::PackedSlopes(Vec::from([tilemap::PackedSlope {
            at: types::Cell { x: 0, y: 0 },
            shape: ShapeNumber(source.shape),
            flip: source.flip(),
            flag: source.bit5,
        }])),
        ..State::default()
    };
    let mark = slopes
        .resolve(ShapeNumber(4), source.flip(), RoomMarkFlag::Set)
        .unwrap();
    let original = RoomCell {
        kind: CellKind::Solid,
        look: types::Look::default(),
        mark: Mark::Slope(mark),
    };
    let admit = |cell| tilemap::RoomCells::new(1, Vec::from([cell])).unwrap();
    assert_eq!(
        live_grid(&state, &admit(original.clone()), &slopes).unwrap(),
        [1, 0, 0, 0x80, 0x64]
    );
    for changed in [
        types::room_cell::SlopeMark {
            flag: RoomMarkFlag::Clear,
            ..mark
        },
        types::room_cell::SlopeMark {
            geometry: TerrainGeometry::Quarters(geometry),
            ..mark
        },
    ] {
        assert_eq!(
            live_grid(
                &state,
                &admit(RoomCell {
                    mark: Mark::Slope(changed),
                    ..original.clone()
                }),
                &slopes
            )
            .err(),
            Some(crate::replay::result::Outcome::DataFailure {
                cut: None,
                source: "shaft packed slope geometry or flag".into(),
            })
        );
    }
}
