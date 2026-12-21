use super::*;
use crate::rom::Rom;
use types::Quarter::{Open, Solid};

#[test]
fn the_tables_decode_shape_by_shape() {
    let mut squares = [0; 4 * SQUARE_SHAPES];
    squares[..8].copy_from_slice(&[0x00, 0x00, 0x80, 0x80, 0x00, 0x80, 0x00, 0x80]);
    let slopes = decode(&squares, &[0; 3 * COLUMNS], &[0; 3 * FACTOR_BYTES]);
    let Some(Shape::Square(half)) = slopes.shape(0) else {
        panic!("shape 0 is square");
    };
    assert_eq!(half.quarters(), [[Open, Open], [Solid, Solid]]);
    let Some(Shape::Square(width)) = slopes.shape(1) else {
        panic!("shape 1 is square");
    };
    assert_eq!(width.quarters(), [[Open, Solid], [Open, Solid]]);
    assert_eq!(slopes.shape(5), None, "the surface table is short");
    let mut surfaces = [0; 8 * COLUMNS];
    surfaces[7 * COLUMNS..7 * COLUMNS + 2].copy_from_slice(&[0x30, 0x0f]);
    let mut factors = [0; 8 * FACTOR_BYTES];
    factors[7 * FACTOR_BYTES..].copy_from_slice(&[0x00, 0x10, 0xc0, 0x00]);
    let complete = decode(&squares, &surfaces, &factors);
    let Some(Shape::Surface(surface)) = complete.shape(7) else {
        panic!("shape 7 is a surface");
    };
    assert_eq!((surface.top(0), surface.top(1)), (0x10, 0x0f), "five bits");
    assert_eq!(surface.factor, 0x00c0);
}

fn rom() -> Option<Rom> {
    let path = crate::rom::test_rom_path();
    let image = std::fs::read(path).ok()?;
    Some(Rom::new(image).unwrap())
}

#[test]
fn the_rom_holds_the_bank_log_shapes() {
    let Some(cartridge) = rom() else {
        return;
    };
    let slopes = load(cartridge.lorom()).unwrap();
    let square = |shape| match slopes.shape(shape) {
        Some(Shape::Square(square)) => square.quarters,
        _ => panic!("shape {shape} has the wrong kind"),
    };
    let surface = |shape| match slopes.shape(shape) {
        Some(Shape::Surface(surface)) => surface,
        _ => panic!("shape {shape} has the wrong kind"),
    };
    assert!(square(0).into_iter().eq([Open, Open, Solid, Solid]));
    assert!(square(1).into_iter().eq([Open, Solid, Open, Solid]));
    assert!(square(2).into_iter().eq([Open, Open, Open, Solid]));
    assert!(square(3).into_iter().eq([Open, Solid, Solid, Solid]));
    assert!(square(4).into_iter().eq([Solid; 4]));
    let triangle = surface(0x12);
    assert!(triangle.tops.into_iter().eq((1..=0x10).rev()));
    assert!(matches!(triangle.factor, 0x00c0));
    let rectangle = surface(0x13);
    assert!(rectangle.tops.into_iter().all(|depth| depth == 0));
    assert!(matches!(rectangle.factor, 0x0100));
    assert!(matches!(surface(0x1b).top(0), 0x14));
    assert!(matches!(surface(0x1f).factor, 0x0050));
    assert!(slopes.shape(0x20).is_none());
}
