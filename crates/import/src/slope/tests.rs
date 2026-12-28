use super::{COLUMNS, FACTOR_BYTES, SQUARE_SHAPES, Shape, decode, load};
use types::Quarter::{Open, Solid};

#[test]
fn the_tables_decode_shape_by_shape() {
    let empty = [0; 4];
    let squares: [[u8; 4]; SQUARE_SHAPES] = [
        [0x00, 0x00, 0x80, 0x80],
        [0x00, 0x80, 0x00, 0x80],
        empty,
        empty,
        empty,
    ];
    let slopes = decode(&squares, &[[0; COLUMNS]; 3], &[[0; FACTOR_BYTES]; 3]);
    let Some(Shape::Square(half)) = slopes.shape(0) else {
        panic!("shape 0 is square");
    };
    assert_eq!(half.quarters(), [[Open, Open], [Solid, Solid]]);
    let Some(Shape::Square(width)) = slopes.shape(1) else {
        panic!("shape 1 is square");
    };
    assert_eq!(width.quarters(), [[Open, Solid], [Open, Solid]]);
    assert_eq!(slopes.shape(5), None, "the surface table is short");
    let mut surfaces = [[0; COLUMNS]; 8];
    surfaces[7][..2].copy_from_slice(&[0x30, 0x0f]);
    let mut factors = [[0; FACTOR_BYTES]; 8];
    factors[7] = [0x00, 0x10, 0xc0, 0x00];
    let complete = decode(&squares, &surfaces, &factors);
    let Some(Shape::Surface(surface)) = complete.shape(7) else {
        panic!("shape 7 is a surface");
    };
    assert_eq!((surface.top(0), surface.top(1)), (0x10, 0x0f), "five bits");
    assert_eq!(surface.factor, 0x00c0);
}

#[test]
#[ignore = "requires the player's ROM"]
fn the_rom_holds_the_bank_log_shapes() {
    let cartridge = crate::rom::required_rom();
    let slopes = load(cartridge.lorom()).unwrap();
    let square = |shape| match slopes.shape(shape) {
        Some(Shape::Square(square)) => square.quarters,
        _ => panic!("shape {shape} has the wrong kind"),
    };
    let surface = |shape| match slopes.shape(shape) {
        Some(Shape::Surface(surface)) => surface,
        _ => panic!("shape {shape} has the wrong kind"),
    };
    let first_difference = |actual: [types::Quarter; 4], expected: [types::Quarter; 4]| {
        actual
            .into_iter()
            .zip(expected)
            .position(|(seen, wanted)| seen != wanted)
    };
    assert_eq!(
        first_difference(square(0), [Open, Open, Solid, Solid]),
        None
    );
    assert_eq!(
        first_difference(square(1), [Open, Solid, Open, Solid]),
        None
    );
    assert_eq!(first_difference(square(2), [Open, Open, Open, Solid]), None);
    assert_eq!(
        first_difference(square(3), [Open, Solid, Solid, Solid]),
        None
    );
    assert_eq!(first_difference(square(4), [Solid; 4]), None);
    let triangle = surface(0x12);
    assert!(triangle.tops.into_iter().eq((1..=0x10).rev()));
    assert!(matches!(triangle.factor, 0x00c0));
    let rectangle = surface(0x13);
    assert!(rectangle.tops.into_iter().all(|depth| depth == 0));
    assert!(matches!(rectangle.factor, 0x0100));
    assert!(matches!(surface(0x1b).top(0), 0x14));
    assert!(matches!(surface(0x1f).factor, 0x0050));
    assert_eq!(slopes.shape(0x20), None, "slopes.shape(0x20) must be None");
}
