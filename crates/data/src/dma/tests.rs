use super::{BusAddress, PALETTE_BUFFER};

#[test]
fn the_address_wraps_within_its_bank() {
    assert_eq!(
        PALETTE_BUFFER.advanced(0x0200),
        BusAddress {
            bank: 0x7E,
            offset: 0xC200
        }
    );
    assert_eq!(
        BusAddress {
            bank: 0x9E,
            offset: 0xFF00
        }
        .advanced(0x0200),
        BusAddress {
            bank: 0x9E,
            offset: 0x0100
        }
    );
}
