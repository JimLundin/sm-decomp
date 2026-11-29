use super::*;
use crate::rom::Rom;

/// The ROM, from `SM_ROM` or the checkout's `rom/sm.smc`; `None` where it isn't present.
fn rom() -> Option<Rom> {
    let path = std::env::var_os("SM_ROM").map_or_else(
        || std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rom/sm.smc"),
        std::path::PathBuf::from,
    );
    let image = std::fs::read(path).ok()?;
    Rom::new(image).ok()
}

#[test]
fn a_cell_set_round_trips_the_bitmap() {
    let bitmap: [u8; MAP_BIT_BYTES] =
        core::array::from_fn(|index| u8::try_from(index).unwrap().wrapping_mul(37));
    let cells = MapCells::from_bitmap(&bitmap);
    assert_eq!(cells.to_bitmap(), bitmap);
    // Byte 81h's most significant bit is the right page's top row, column 8; byte 7Fh's
    // least significant the left page's last row, column 31.
    let mut one = [0; MAP_BIT_BYTES];
    one[0x81] = 0x80;
    one[0x7F] = 0x01;
    let mut expected = MapCells::default();
    expected.0[0] = 1 << 40;
    expected.0[31] = 1 << 31;
    assert_eq!(MapCells::from_bitmap(&one), expected);
}

#[test]
fn every_mapped_area_loads_from_the_rom() {
    let Some(cartridge) = rom() else {
        return;
    };
    let maps = AreaMaps::load(cartridge.lorom()).unwrap();
    assert_eq!(maps.0.len(), MAPPED_AREAS.len());
    for map in &maps.0 {
        assert_eq!(map.tiles.len(), MAP_TILEMAP_WORDS);
        assert_eq!(map.beyond.len(), BEYOND_WORDS);
        // Every map's top row is padding: no room is on it, so no station reveals it.
        assert_eq!(map.station.0[0], 0);
    }
    // Brinstar's map station reveals cells; the map tiles are in bank $B5, and Brinstar's
    // beyond pictures are Crateria's map, the block after its own.
    let of = |area| maps.0.iter().find(|map| map.area == area).unwrap();
    let brinstar = of(Area::Brinstar);
    assert_ne!(brinstar.station, MapCells::default());
    assert!(brinstar.tiles.iter().any(|&word| word & 0x03ff != 0x001f));
    assert_eq!(brinstar.beyond, of(Area::Crateria).tiles[..BEYOND_WORDS]);
}
