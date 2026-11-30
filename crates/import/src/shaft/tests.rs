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
