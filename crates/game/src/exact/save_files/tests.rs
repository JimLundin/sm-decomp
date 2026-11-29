use super::*;
use types::Area;

#[test]
fn opaque_payload_and_battery_round_trip() {
    let format = Format::test_format();
    let image = BatteryImage::new(
        (0..types::save_files::IMAGE_BYTES)
            .map(|i| (i.wrapping_mul(7) ^ (i >> 4)).to_le_bytes()[0])
            .collect(),
    )
    .unwrap();
    assert_eq!(format.image(&format.cartridge(&image)), image);
    let payload = EncodedRun::new(
        (0..u16::try_from(types::save_files::PAYLOAD_WORDS).unwrap())
            .map(|word| word.wrapping_mul(9187).wrapping_add(39))
            .collect(),
    )
    .unwrap();
    assert_eq!(format.encode(&format.decode(&payload)), payload);
}

#[test]
fn packed_maps_project_selected_cells_in_order_without_ceres() {
    let format = Format::test_format();
    let mut run = format.decode(&EncodedRun::zeroed());
    run.maps[Area::Crateria].as_mut_slice()[47] = 0x11;
    run.maps[Area::Crateria].as_mut_slice()[12] = 0x22;
    run.maps[Area::Crateria].as_mut_slice()[13] = 0x33;
    run.maps[Area::Brinstar].as_mut_slice()[33] = 0x44;
    run.maps[Area::Ceres].as_mut_slice()[47] = 0x55;
    let payload = format.encode(&run);
    assert_eq!(payload.as_slice()[174..176], [0x2211, 0x4411]);
    let decoded = format.decode(&payload);
    assert_eq!(decoded.maps[Area::Crateria].as_slice()[47], 0x11);
    assert_eq!(decoded.maps[Area::Crateria].as_slice()[13], 0);
    assert_eq!(decoded.maps[Area::Ceres].as_slice()[47], 0);
}
