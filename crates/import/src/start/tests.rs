use crate::rom::Lorom;

/// An invented image: Ceres's list of starts names an entry whose room, view and offsets are
/// invented, and her row's colours are invented too.
#[test]
fn the_start_is_ceres_first_with_her_in_the_middle_of_the_view_offset_by_its_own() {
    let mut image = vec![0_u8; 0x0d_0200];
    let mut put = |at: usize, word: u16| {
        image[at..at + 2].copy_from_slice(&word.to_le_bytes());
    };
    // The list of Ceres's starts, then its first entry.
    put(0x44b5 + 12, 0xd000);
    put(0x5000, 0xdf45);
    put(0x5006, 0x0100);
    put(0x5008, 0x0200);
    put(0x500a, 0x0048);
    put(0x500c, 0x0010);
    for place in 0..16 {
        put(
            0x0d_0180 + place * 2,
            0x0100 + u16::try_from(place).unwrap(),
        );
    }
    let start = super::import(Lorom::new(&image)).unwrap();
    assert_eq!(start.room, data::room::RoomKey::from_room_pointer(0xdf45));
    assert_eq!(start.view, (0x0100, 0x0200));
    assert_eq!(start.her, (0x0100 + 0x80 + 0x10, 0x0200 + 0x48));
    assert_eq!(start.her_row.0[3].bits(), 0x0103);
    assert!(super::import(Lorom::new(&image[..0x4000])).is_err());
}
