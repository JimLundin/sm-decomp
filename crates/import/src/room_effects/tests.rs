use super::{
    DELETE, Lorom, Place, Reader, SMOKE, SPRITEMAP_BANK, SheetBuilder, Why, finite_clip,
    shaft_burst,
};
use crate::rom::{write_test_bytes, write_test_words};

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
    let mut image = vec![0; crate::rom::Rom::SIZE];
    let map = Place::new(SPRITEMAP_BANK, 0x8000);
    let clip_start = Lorom::new(&image).file_offset(SMOKE).unwrap();
    let map_start = Lorom::new(&image).file_offset(map).unwrap();
    write_test_bytes(&mut image, map_start, &[1]);
    write_test_words(&mut image, SMOKE, &[5, 0x8000, DELETE]);
    let read = Reader::new(Lorom::new(&image), "test smoke");
    let [frame] = finite_clip(read, SMOKE, &mut SheetBuilder::new(read)).unwrap();
    assert_eq!(frame.hold.get(), 5);
    assert_eq!(frame.sprites.entries.len(), 1);

    write_test_bytes(&mut image, clip_start + 4, &[0]);
    let smoke_reader = Reader::new(Lorom::new(&image), "test smoke");
    assert_eq!(
        finite_clip::<1>(smoke_reader, SMOKE, &mut SheetBuilder::new(smoke_reader)),
        Err(smoke_reader.refused(Why::Layout))
    );
}
