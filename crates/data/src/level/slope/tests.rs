use super::{COLUMNS, Quarter, Shape, Slopes, Square, Surface};

#[test]
fn authored_catalog_can_place_a_step_after_32_surfaces() {
    let surface = Shape::Surface(Surface {
        tops: [8; COLUMNS],
        factor: 193,
    });
    let step = Shape::Square(Square {
        quarters: [
            Quarter::Solid,
            Quarter::Open,
            Quarter::Solid,
            Quarter::Solid,
        ],
    });
    let shapes = std::iter::repeat_n(surface, 32)
        .chain(std::iter::once(step))
        .collect();
    let slopes = Slopes::from_shapes(shapes);

    assert_eq!(slopes.shape(0), Some(surface));
    assert_eq!(slopes.shape(32), Some(step));
    assert_eq!(slopes.shape(33), None, "slopes.shape(33) must be None");
}
