use super::*;
use crate::rom::Rom;
use data::room::Area;

fn rom() -> Option<Rom> {
    let path = crate::rom::test_rom_path();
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
        assert_eq!(
            map.pictures.len(),
            usize::from(MAP_PICTURE_COLUMNS) * usize::from(MAP_ROWS)
        );
        assert_eq!(map.station.0[0], 0);
    }
    let of = |area| maps.0.iter().find(|map| map.area == area).unwrap();
    let brinstar = of(Area::Brinstar);
    assert_ne!(brinstar.station, MapCells::default());
    assert!(
        brinstar
            .pictures
            .iter()
            .any(|look| look.picture.index() != 0x001f)
    );
    let crateria = of(Area::Crateria);
    for y in 0..usize::from(MAP_ROWS) {
        assert_eq!(brinstar.picture(64, y), crateria.picture(0, y));
        assert_eq!(brinstar.picture(65, y), crateria.picture(1, y));
    }
}
