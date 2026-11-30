use super::*;
use crate::rom::Rom;
use data::assets::art::{Colour, PaletteRow, TileRef};
use data::assets::art::{Tile, TileSheet};
use data::assets::tilesets::{BRINSTAR, CERES, SHARED_BLOCKS};

/// The ROM, from `SM_ROM` or the checkout's `rom/sm.smc`; `None` where it isn't present.
fn rom() -> Option<Rom> {
    let path = std::env::var_os("SM_ROM").map_or_else(
        || std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rom/sm.smc"),
        std::path::PathBuf::from,
    );
    Some(Rom::new(std::fs::read(path).ok()?).unwrap())
}

#[test]
fn an_entry_is_four_little_endian_words_in_reading_order_each_a_cell() {
    let looks = looks(&[1, 0x20, 2, 0x44, 3, 0x88, 4, 0xdc, 9]);
    let cell = |tile, palette, priority, flip_x, flip_y| Cell {
        tile: TileRef(tile),
        palette: PaletteRow(palette),
        priority,
        flip_x,
        flip_y,
    };
    assert_eq!(
        looks,
        [BlockLook::from_cells([
            cell(1, 0, true, false, false),
            cell(2, 1, false, true, false),
            cell(3, 2, false, false, true),
            cell(4, 7, false, true, true),
        ])]
    );
}

#[test]
fn a_tile_takes_each_pixel_from_a_bit_of_each_of_four_planes() {
    let mut bytes = [0; 32];
    // Row 0: pixel 0 has plane 0, pixel 1 plane 1; row 7: pixel 7 has planes 2 and 3.
    bytes[0] = 0x80;
    bytes[1] = 0x40;
    bytes[30] = 0x01;
    bytes[31] = 0x01;
    let tile = sheet(&bytes, Depth::Four).unwrap().0[0];
    assert_eq!(tile.0[0][..2], [1, 2]);
    assert_eq!(tile.0[7][7], 12);
    let lit = tile.0.iter().flatten().filter(|&&pixel| pixel != 0).count();
    assert_eq!(lit, 3);
}

#[test]
fn tiles_and_palettes_that_end_partway_are_refused() {
    assert_eq!(
        sheet(&[0; 32], Depth::Four).map(|sheet| sheet.0.len()),
        Some(1)
    );
    assert_eq!(sheet(&[0; 32 + 1], Depth::Four), None);
    assert_eq!(palettes(&[0; ROW_BYTES - 2]), None);
}

#[test]
fn every_registered_tileset_imports_from_the_rom() {
    let Some(cartridge) = rom() else {
        return;
    };
    let world = crate::world::import(cartridge.lorom(), &crate::world::LOADED).unwrap();
    let tilesets = import(cartridge.lorom(), &world).unwrap();
    assert_eq!(tilesets.shared.looks.len(), usize::from(SHARED_BLOCKS));
    assert_eq!(tilesets.sets.len(), TILESETS.names().len());
    for (id, tileset) in TILESETS.ids().zip(&tilesets.sets) {
        assert_eq!(tileset.id, id);
        assert!(!tileset.sheet.0.is_empty(), "{id:?}");
        assert!(tileset.palettes.rows().next().is_some(), "{id:?}");
        assert_eq!(tileset.uses_shared, id == BRINSTAR, "{id:?}");
    }
    // Slice 0's Brinstar tileset draws every tile number; Ceres's draws from block 0.
    for number in 0..0x400 {
        assert!(tilesets.block(BRINSTAR, number).is_some());
    }
    // Compared as a bool, so a failure shows no imported content.
    let first = tilesets.get(CERES).unwrap().looks.first().copied();
    let drawn_first = tilesets.block(CERES, 0) == first;
    assert!(drawn_first);
}

#[test]
fn tilesets_come_back_from_the_content_codec_as_they_went_in() {
    let mut tile = Tile::default();
    tile.0[2][5] = 15;
    let look = BlockLook::from_cells(
        [Cell {
            tile: TileRef(0x3ff),
            palette: PaletteRow(7),
            priority: true,
            flip_x: false,
            flip_y: true,
        }; 4],
    );
    let mut palette = [0; ROW_COLOURS];
    palette[ROW_COLOURS - 1] = 0x801f;
    let tilesets = Tilesets {
        shared: SharedElements { looks: vec![look] },
        sets: vec![
            Tileset::default(),
            Tileset {
                id: CERES,
                sheet: TileSheet(vec![tile, Tile::default()]),
                looks: vec![BlockLook::default(), look],
                palettes: PaletteSet::from(vec![palette]),
                uses_shared: true,
            },
        ],
    };
    let encoding = canonical::to_bytes(&tilesets);
    assert_eq!(canonical::from_bytes(&encoding), Ok(tilesets));
}

#[test]
fn a_tileset_palette_keeps_the_ignored_bits_in_its_exact_words_and_codec() {
    let mut words = [0x001f; ROW_COLOURS];
    words[2] = 0xda93;
    words[ROW_COLOURS - 1] |= 0x8000;
    let bytes: Vec<_> = words.into_iter().flat_map(u16::to_le_bytes).collect();
    let palette = palettes(&bytes).unwrap();
    let mut expected = [Colour::new(0x001f).unwrap(); ROW_COLOURS];
    expected[2] = Colour::new(0x5a93).unwrap();
    assert_eq!(palette.rows().next().unwrap().0, expected);
    assert_eq!(palette.words().collect::<Vec<_>>(), [words]);
    let legacy_encoding = canonical::to_bytes(&vec![words]);
    assert_eq!(canonical::to_bytes(&palette), legacy_encoding);
    let restored: PaletteSet = canonical::from_bytes(&legacy_encoding).unwrap();
    assert_eq!(restored.words().collect::<Vec<_>>(), [words]);
}
