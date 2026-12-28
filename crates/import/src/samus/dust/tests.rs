use super::{
    FOLLOWING_CLOCKS, INITIAL_CLOCK, LOOKS, Lorom, NonZeroU16, Refused, SpriteAttributes, Why,
    import,
};
use crate::rom::{write_test_bytes, write_test_words};

#[test]
fn dust_looks_keep_their_order_attributes_and_visible_durations() {
    let mut image = vec![0; crate::rom::Rom::SIZE];
    let rom = Lorom::new(&image);
    let initial = rom.file_offset(INITIAL_CLOCK).unwrap();
    let following = rom.file_offset(FOLLOWING_CLOCKS).unwrap();
    image.truncate(initial + 2);
    write_test_words(&mut image, LOOKS, &[0xa201, 0x4403, 0x8905, 0x3007]);
    write_test_words(&mut image, INITIAL_CLOCK, &[5]);
    write_test_words(&mut image, FOLLOWING_CLOCKS, &[2, 8, 1]);

    let art = import(Lorom::new(&image)).unwrap();
    assert_eq!(
        art.looks.map(SpriteAttributes::word),
        [0xa201, 0x4403, 0x8905, 0x3007]
    );
    assert_eq!(art.visits.map(NonZeroU16::get), [4, 2, 8, 1]);
    assert_eq!(
        import(Lorom::new(image.split_last().unwrap().1)),
        Err(Refused::new("wall-jump dust durations", Why::Outside))
    );
    write_test_bytes(&mut image, initial, &[1]);
    assert_eq!(
        import(Lorom::new(&image)),
        Err(Refused::new("wall-jump dust durations", Why::Range))
    );
    write_test_bytes(&mut image, initial, &[5]);
    write_test_bytes(&mut image, following + 2, &[0]);
    assert_eq!(
        import(Lorom::new(&image)),
        Err(Refused::new("wall-jump dust durations", Why::Range))
    );
}
