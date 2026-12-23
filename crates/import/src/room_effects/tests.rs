use super::{
    DELETE, Lorom, Place, Reader, SMOKE, SPRITEMAP_BANK, SheetBuilder, Why, finite_clip,
    shaft_burst,
};

#[test]
#[ignore = "requires the player's ROM"]
fn authenticated_release_supplies_both_effects() {
    let rom = crate::rom::required_rom();
    let art = shaft_burst(rom.lorom()).unwrap();
    assert!(
        art.smoke
            .iter()
            .all(|frame| frame.sprites.entries.len() == 1)
    );
    assert!(
        art.small_explosion
            .iter()
            .any(|frame| frame.sprites.entries.len() > 1)
    );
}

#[test]
fn finite_clip_preserves_pictures_and_rejects_extra_control() {
    let mut image = vec![0; crate::rom::Rom::SIZE];
    let map = Place::new(SPRITEMAP_BANK, 0x8000);
    let clip_start = Lorom::new(&image).file_offset(SMOKE).unwrap();
    let map_start = Lorom::new(&image).file_offset(map).unwrap();
    image[map_start] = 1;
    let [delete_lo, delete_hi] = DELETE.to_le_bytes();
    let bytes = [5, 0, 0, 0x80, delete_lo, delete_hi];
    image[clip_start..clip_start + bytes.len()].copy_from_slice(&bytes);
    let read = Reader::new(Lorom::new(&image), "test smoke");
    let [frame] = finite_clip(read, SMOKE, &mut SheetBuilder::new(read)).unwrap();
    assert_eq!(frame.hold.get(), 5);
    assert_eq!(frame.sprites.entries.len(), 1);

    image[clip_start + 4] = 0;
    let smoke_reader = Reader::new(Lorom::new(&image), "test smoke");
    assert_eq!(
        finite_clip::<1>(smoke_reader, SMOKE, &mut SheetBuilder::new(smoke_reader)),
        Err(smoke_reader.refused(Why::Layout))
    );
}
