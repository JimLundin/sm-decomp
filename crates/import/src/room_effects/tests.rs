use super::*;

#[test]
#[ignore = "requires the player's ROM"]
fn authenticated_release_supplies_both_effects() {
    let path = std::env::var_os("SM_ROM").unwrap();
    let rom = crate::rom::Rom::new(std::fs::read(path).unwrap()).unwrap();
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
    let map = RomAddress::new(SPRITEMAP_BANK, MIN_POINTER);
    let clip_start = Lorom::new(&image).file_offset(SMOKE).unwrap();
    let map_start = Lorom::new(&image).file_offset(map).unwrap();
    image[map_start] = 1;
    let mut bytes = [5, 0, 0, 0x80, 0, 0];
    bytes[4..].copy_from_slice(&DELETE.to_le_bytes());
    image[clip_start..clip_start + bytes.len()].copy_from_slice(&bytes);
    let [frame] = finite_clip(Lorom::new(&image), SMOKE).unwrap();
    assert_eq!(frame.hold.get(), 5);
    assert_eq!(frame.sprites.entries.len(), 1);

    image[clip_start + 4] = 0;
    assert!(finite_clip::<1>(Lorom::new(&image), SMOKE).is_err());
}
