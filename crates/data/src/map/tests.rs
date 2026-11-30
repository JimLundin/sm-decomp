use super::*;

#[test]
fn a_cell_set_round_trips_the_bitmap() {
    let bitmap: [u8; MAP_BIT_BYTES] =
        core::array::from_fn(|index| u8::try_from(index).unwrap().wrapping_mul(37));
    let cells = MapCells::from_bitmap(&bitmap);
    assert_eq!(cells.to_bitmap(), bitmap);
    // Byte 81h's most significant bit is the right page's top row, column 8; byte 7Fh's
    // least significant the left page's last row, column 31.
    let mut one = [0; MAP_BIT_BYTES];
    one[0x81] = 0x80;
    one[0x7F] = 0x01;
    let mut expected = MapCells::default();
    expected.0[0] = 1 << 40;
    expected.0[31] = 1 << 31;
    assert_eq!(MapCells::from_bitmap(&one), expected);
}
