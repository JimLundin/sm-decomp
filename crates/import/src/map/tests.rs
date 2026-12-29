use super::{MAP_PICTURE_COLUMNS, MAP_ROWS, MapCells, load};
use types::Area;

#[test]
#[ignore = "requires the player's ROM"]
fn every_mapped_area_loads_from_the_rom() {
    let cartridge = crate::rom::required_rom();
    let maps = load(cartridge.lorom()).unwrap();
    for &area in Area::ALL {
        let map = maps.get(area);
        assert_eq!(
            map.pictures.len(),
            usize::from(MAP_PICTURE_COLUMNS) * usize::from(MAP_ROWS)
        );
        assert_eq!(map.station.0[0], 0);
    }
    let brinstar = maps.get(Area::Brinstar);
    assert!(
        brinstar.station.ne(&MapCells::default()),
        "Brinstar has no station cells"
    );
    assert_ne!(
        brinstar
            .pictures
            .iter()
            .position(|look| look.picture.index() != 0x001f),
        None
    );
    let crateria = maps.get(Area::Crateria);
    for y in 0..usize::from(MAP_ROWS) {
        assert!(
            brinstar.picture(64, y).eq(&crateria.picture(0, y)),
            "Brinstar column 64 differs from Crateria column 0 in row {y}"
        );
        assert!(
            brinstar.picture(65, y).eq(&crateria.picture(1, y)),
            "Brinstar column 65 differs from Crateria column 1 in row {y}"
        );
    }
}
