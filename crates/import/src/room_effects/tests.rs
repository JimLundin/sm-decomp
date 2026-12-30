use super::{
    DELETE, Lorom, Reader, RomAddress, SMOKE, SPRITEMAP_BANK, SheetBuilder, Why, finite_clip,
    shaft_burst,
};
use crate::rom::{TestPatch, blank_image, patched_image, test_offset};

#[test]
#[ignore = "requires the player's ROM"]
fn authenticated_release_supplies_both_effects() {
    let rom = crate::rom::required_rom();
    let art = shaft_burst(rom.lorom()).unwrap();
    assert_eq!(
        art.smoke
            .iter()
            .position(|frame| frame.sprites.entries.len() != 1),
        None
    );
    assert_ne!(
        art.small_explosion
            .iter()
            .position(|frame| frame.sprites.entries.len() > 1),
        None
    );
}

#[test]
fn finite_clip_preserves_pictures_and_rejects_extra_control() {
    let map = RomAddress::new(SPRITEMAP_BANK, 0x8000);
    let clip_start = test_offset(SMOKE);
    let image = blank_image(
        crate::rom::Rom::SIZE,
        &[
            TestPatch::bytes(test_offset(map), &[1]),
            TestPatch::words(SMOKE, &[5, 0x8000, DELETE]),
        ],
    );
    let read = Reader::new(Lorom::new(&image), "test smoke");
    let [frame] = finite_clip(read, SMOKE, &mut SheetBuilder::default()).unwrap();
    assert_eq!(frame.hold.get(), 5);
    assert_eq!(frame.sprites.entries.len(), 1);

    let extra = patched_image(&image, &[TestPatch::bytes(clip_start + 4, &[0])]);
    let smoke_reader = Reader::new(Lorom::new(&extra), "test smoke");
    assert_eq!(
        finite_clip::<1>(smoke_reader, SMOKE, &mut SheetBuilder::default()),
        Err(smoke_reader.refused(Why::Layout))
    );
}
