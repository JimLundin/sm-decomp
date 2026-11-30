use super::*;
use crate::rom::Rom;
use data::room::Area;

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
fn every_mapped_area_loads_from_the_rom() {
    let Some(cartridge) = rom() else {
        return;
    };
    let maps = load(cartridge.lorom()).unwrap();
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
