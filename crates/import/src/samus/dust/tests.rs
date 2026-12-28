use super::{
    FOLLOWING_CLOCKS, INITIAL_CLOCK, LOOKS, Lorom, NonZeroU16, Refused, SpriteAttributes, Why,
    import,
};
use crate::rom::{TestPatch, blank_image, patched_image, test_offset};

#[test]
fn dust_looks_keep_their_order_attributes_and_visible_durations() {
    let initial = test_offset(INITIAL_CLOCK);
    let following = test_offset(FOLLOWING_CLOCKS);
    let image = blank_image(
        initial + 2,
        &[
            TestPatch::words(LOOKS, &[0xa201, 0x4403, 0x8905, 0x3007]),
            TestPatch::words(INITIAL_CLOCK, &[5]),
            TestPatch::words(FOLLOWING_CLOCKS, &[2, 8, 1]),
        ],
    );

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
    let short_initial = patched_image(&image, &[TestPatch::bytes(initial, &[1])]);
    assert_eq!(
        import(Lorom::new(&short_initial)),
        Err(Refused::new("wall-jump dust durations", Why::Range))
    );
    let zero_following = patched_image(
        &image,
        &[
            TestPatch::bytes(initial, &[5]),
            TestPatch::bytes(following + 2, &[0]),
        ],
    );
    assert_eq!(
        import(Lorom::new(&zero_following)),
        Err(Refused::new("wall-jump dust durations", Why::Range))
    );
}
