use super::{COLUMNS, FACTOR_BYTES, SQUARE_SHAPES, Shape, decode, load};
use data::level::slope::{Square, Surface};
use types::Quarter::{Open, Solid};

const fn square(quarters: [types::Quarter; 4]) -> Shape {
    Shape::Square(Square { quarters })
}

const fn surface(tops: [u8; COLUMNS], factor: u16) -> Shape {
    Shape::Surface(Surface { tops, factor })
}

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
    let blank = [0; COLUMNS];
    let none = [0; FACTOR_BYTES];
    let slopes = decode(&squares, &[blank, blank, blank], &[none, none, none]);
    assert_eq!(slopes.shape(0), Some(square([Open, Open, Solid, Solid])));
    assert_eq!(slopes.shape(1), Some(square([Open, Solid, Open, Solid])));
    assert_eq!(slopes.shape(5), None, "the surface table is short");
    let tops = [0x30, 0x0f, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    let surfaces = [blank, blank, blank, blank, blank, blank, blank, tops];
    let factors = [
        none,
        none,
        none,
        none,
        none,
        none,
        none,
        [0x00, 0x10, 0xc0, 0x00],
    ];
    let complete = decode(&squares, &surfaces, &factors);
    let five_bits = [0x10, 0x0f, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    assert_eq!(
        complete.shape(7),
        Some(surface(five_bits, 0x00c0)),
        "five bits"
    );
}

#[test]
#[ignore = "requires the player's ROM"]
fn the_rom_holds_the_bank_log_shapes() {
    let cartridge = crate::rom::required_rom();
    let slopes = load(cartridge.lorom()).unwrap();
    let decoded = |shape| match slopes.shape(shape) {
        Some(Shape::Surface(surface)) => Some(surface),
        _ => None,
    };
    assert_eq!(slopes.shape(0), Some(square([Open, Open, Solid, Solid])));
    assert_eq!(slopes.shape(1), Some(square([Open, Solid, Open, Solid])));
    assert_eq!(slopes.shape(2), Some(square([Open, Open, Open, Solid])));
    assert_eq!(slopes.shape(3), Some(square([Open, Solid, Solid, Solid])));
    assert_eq!(slopes.shape(4), Some(square([Solid; 4])));
    let falling = [16, 15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1];
    assert_eq!(slopes.shape(0x12), Some(surface(falling, 0x00c0)));
    assert_eq!(slopes.shape(0x13), Some(surface([0; COLUMNS], 0x0100)));
    assert_eq!(decoded(0x1b).map(|found| found.top(0)), Some(0x14));
    assert_eq!(decoded(0x1f).map(|found| found.factor), Some(0x0050));
    assert_eq!(slopes.shape(0x20), None, "slopes.shape(0x20) must be None");
}
