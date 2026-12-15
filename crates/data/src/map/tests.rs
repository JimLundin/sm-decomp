use super::*;

#[test]
fn a_cell_set_round_trips_the_bitmap() {
    let bitmap: [u8; MAP_BIT_BYTES] =
        core::array::from_fn(|index| u8::try_from(index).unwrap().wrapping_mul(37));
    let cells = MapCells::from_bitmap(&bitmap);
    assert_eq!(cells.to_bitmap(), bitmap);
    let mut one = [0; MAP_BIT_BYTES];
    one[0x81] = 0x80;
    one[0x7F] = 0x01;
    let mut expected = MapCells::default();
    expected.0[0] = 1 << 40;
    expected.0[31] = 1 << 31;
    assert_eq!(MapCells::from_bitmap(&one), expected);
}

#[test]
fn every_bitmap_bit_addresses_its_map_cell() {
    for byte in 0..MAP_BIT_BYTES {
        for bit in 0..u8::BITS {
            let mut bitmap = [0; MAP_BIT_BYTES];
            bitmap[byte] = 0x80 >> bit;
            let row = byte % PAGE_BYTES / ROW_BYTES;
            let column = (byte / PAGE_BYTES)
                .wrapping_mul(usize::from(PAGE_COLUMNS))
                .wrapping_add((byte % ROW_BYTES).wrapping_mul(8));
            let mut expected = MapCells::default();
            expected.0[row] = (1 << column) << bit;
            assert_eq!(MapCells::from_bitmap(&bitmap), expected);
            assert_eq!(expected.to_bitmap(), bitmap);
        }
    }
}
