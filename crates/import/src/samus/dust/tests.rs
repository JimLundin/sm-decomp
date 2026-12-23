use super::{
    FOLLOWING_CLOCKS, INITIAL_CLOCK, LOOKS, Lorom, NonZeroU16, Refused, SpriteAttributes, Why,
    import,
};

#[test]
fn dust_looks_keep_their_order_attributes_and_visible_durations() {
    let mut image = vec![0; crate::rom::Rom::SIZE];
    let rom = Lorom::new(&image);
    let at = rom.file_offset(LOOKS).unwrap();
    let initial = rom.file_offset(INITIAL_CLOCK).unwrap();
    let following = rom.file_offset(FOLLOWING_CLOCKS).unwrap();
    image.truncate(initial + 2);
    image[at..at + 8].copy_from_slice(&[1, 0xa2, 3, 0x44, 5, 0x89, 7, 0x30]);
    image[initial..].copy_from_slice(&[5, 0]);
    image[following..following + 6].copy_from_slice(&[2, 0, 8, 0, 1, 0]);

    let art = import(Lorom::new(&image)).unwrap();
    assert_eq!(
        art.looks.map(SpriteAttributes::word),
        [0xa201, 0x4403, 0x8905, 0x3007]
    );
    assert_eq!(art.visits.map(NonZeroU16::get), [4, 2, 8, 1]);
    assert_eq!(
        import(Lorom::new(&image[..image.len() - 1])),
        Err(Refused::new("wall-jump dust durations", Why::Outside))
    );
    image[initial] = 1;
    assert_eq!(
        import(Lorom::new(&image)),
        Err(Refused::new("wall-jump dust durations", Why::Range))
    );
    image[initial] = 5;
    image[following + 2] = 0;
    assert_eq!(
        import(Lorom::new(&image)),
        Err(Refused::new("wall-jump dust durations", Why::Range))
    );
}
