use super::*;
use crate::assets::art::{Cell, TileRef};

/// A look whose cells name the block and the looks it came from.
fn look(source: u16, block: u16) -> BlockLook {
    let cell = Cell {
        tile: TileRef((source << 12) | block),
        ..Cell::default()
    };
    BlockLook::from_cells([cell; 4])
}

fn tilesets() -> Tilesets {
    let own = |id, uses_shared| Tileset {
        id,
        looks: (0..0x300).map(|block| look(2, block)).collect(),
        uses_shared,
        ..Tileset::default()
    };
    Tilesets {
        shared: SharedElements {
            looks: (0..SHARED_BLOCKS).map(|block| look(1, block)).collect(),
        },
        sets: vec![own(BRINSTAR, true), own(CERES, false)],
    }
}

#[test]
fn a_tileset_with_the_shared_elements_draws_them_first_and_its_own_from_100h() {
    let tilesets = tilesets();
    assert_eq!(tilesets.block(BRINSTAR, 0xff), Some(look(1, 0xff)));
    assert_eq!(tilesets.block(BRINSTAR, 0x100), Some(look(2, 0)));
    assert_eq!(tilesets.block(BRINSTAR, 0x3ff), Some(look(2, 0x2ff)));
    assert_eq!(tilesets.block(CERES, 0x10), Some(look(2, 0x10)));
    assert_eq!(tilesets.block(CERES, 0x300), None);
    assert_eq!(tilesets.block(CERES_ESCAPE, 0), None);
}

#[test]
fn each_tileset_has_its_place_as_its_id_and_a_name_of_its_own() {
    for (place, entry) in TILESETS.iter().enumerate() {
        assert_eq!(usize::from(entry.id.0), place);
        assert_eq!(name(entry.id), Some(entry.name));
        assert!(
            TILESETS
                .iter()
                .take(place)
                .all(|other| other.name != entry.name)
        );
    }
    assert_eq!(name(TilesetId(7)), None);
}
