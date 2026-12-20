use super::*;

#[test]
fn station_assets_preserve_order_and_signed_coefficients() {
    let mut image = vec![0; crate::rom::Rom::SIZE];
    let empty = Lorom::new(&image);
    let overlay_at = empty.file_offset(OVERLAY).unwrap();
    let platform_at = empty.file_offset(PLATFORM).unwrap();
    let rotation_at = empty.file_offset(ROTATION).unwrap();
    image.truncate(overlay_at + OVERLAY_BYTES);
    image[rotation_at..rotation_at + 6].copy_from_slice(&[2, 1, 254, 255, 0, 1]);
    image[platform_at..platform_at + 8].copy_from_slice(&[1, 2, 3, 4, 8, 7, 6, 5]);
    image[overlay_at] = 0x42;

    let shaft = import(Lorom::new(&image)).unwrap();
    assert_eq!(
        shaft.rotation[0],
        RotationSample {
            hold: 258,
            cross: -2,
            diagonal: 256
        }
    );
    assert_eq!(shaft.platform, [[1, 2, 3, 4], [8, 7, 6, 5]]);
    assert_eq!(shaft.overlay[0], 0x42);
    assert_eq!(
        import(Lorom::new(&image[..image.len() - 1])),
        Err(Refused::new(
            "shaft overlay strip",
            crate::reader::Why::Outside
        ))
    );
}

#[test]
#[ignore = "player ROM"]
fn the_placed_vent_and_all_four_puff_directions_use_separate_contact_families() {
    let rom = crate::rom::Rom::new(std::fs::read(crate::rom::test_rom_path()).unwrap()).unwrap();
    let figures = vent::import(rom.lorom()).unwrap();
    assert_eq!(figures.placed.pieces().len(), 0);
    assert_eq!(figures.placed.contact_boxes().len(), 1);
    assert_eq!(<[i16; 4]>::from(figures.placed.contact_boxes()[0]), [0; 4]);
    assert_ne!(
        figures.placed_reactions.unwrap().touch,
        figures.puff_reactions.unwrap().touch
    );
    for (_, direction) in &figures.puffs {
        assert_eq!(direction.len(), 7);
        assert_eq!(
            direction.each_ref().map(|art| art.contact_boxes().len()),
            [1, 1, 1, 1, 1, 0, 0]
        );
    }
}
