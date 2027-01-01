use super::{
    BlockLook, BlockSource, Depth, ENTRY_BYTES, PaletteSet, ROW_BYTES, SharedElements, TILESETS,
    Tileset, Tilesets, import, looks, palettes, sheet,
};
use data::assets::art::{BackgroundPriority, Cell, Colour, PaletteRow, ROW_COLOURS, TileRef};
use data::assets::art::{Tile, TileSheet};
use data::assets::tilesets::{BRINSTAR, CERES, SHARED_BLOCKS};
use data::level::AxisFlip;
use rooms::loader::TilesetId;

#[test]
fn an_entry_is_four_little_endian_words_in_reading_order_each_a_cell() {
    use AxisFlip::{Normal, Reversed};
    use BackgroundPriority::{Behind, Front};

    let looks = looks(&[1, 0x20, 2, 0x44, 3, 0x88, 4, 0xdc]).unwrap();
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
            cell(1, 0, Front, Normal, Normal),
            cell(2, 1, Behind, Reversed, Normal),
            cell(3, 2, Behind, Normal, Reversed),
            cell(4, 7, Behind, Reversed, Reversed),
        ])]
    );
}

#[test]
fn a_tile_takes_each_pixel_from_a_bit_of_each_of_four_planes() {
    const PLANE_ZERO: u8 = 0x80;
    const PLANE_ONE: u8 = 0x40;
    const PLANE_TWO: u8 = 0x01;
    const PLANE_THREE: u8 = 0x01;
    const EMPTY_ROW: [u8; 2] = [0; 2];
    let low_rows = [
        [PLANE_ZERO, PLANE_ONE],
        EMPTY_ROW,
        EMPTY_ROW,
        EMPTY_ROW,
        EMPTY_ROW,
        EMPTY_ROW,
        EMPTY_ROW,
        EMPTY_ROW,
    ];
    let high_rows = [
        EMPTY_ROW,
        EMPTY_ROW,
        EMPTY_ROW,
        EMPTY_ROW,
        EMPTY_ROW,
        EMPTY_ROW,
        EMPTY_ROW,
        [PLANE_TWO, PLANE_THREE],
    ];
    let pairs = [low_rows, high_rows];
    let bytes = pairs.as_flattened().as_flattened();
    let Tile(pixels) = sheet(bytes, Depth::Four)
        .unwrap()
        .as_slice()
        .first()
        .copied()
        .expect("one tile");
    assert_eq!(pixels[0].first_chunk::<2>(), Some(&[1, 2]));
    assert_eq!(pixels[7][7], 12);
    let lit = pixels.iter().flatten().filter(|&&pixel| pixel != 0).count();
    assert_eq!(lit, 3);
}

#[test]
fn tiles_looks_and_palettes_that_end_partway_are_refused() {
    assert_eq!(
        sheet(&[0; 32], Depth::Four).map(|sheet| sheet.as_slice().len()),
        Some(1)
    );
    assert_eq!(sheet(&[0; 32 + 1], Depth::Four), None);
    assert_eq!(looks(&[0; ENTRY_BYTES + 1]), None);
    assert_eq!(palettes(&[0; ROW_BYTES - 2]), None);
}

#[test]
#[ignore = "requires the player's ROM"]
fn every_registered_tileset_imports_from_the_rom() {
    let cartridge = crate::rom::required_rom();
    let world = crate::world::import(cartridge.lorom(), &crate::world::LOADED).unwrap();
    let tilesets = import(cartridge.lorom(), &world).unwrap();
    assert_eq!(tilesets.shared.looks.len(), usize::from(SHARED_BLOCKS));
    assert_eq!(tilesets.sets.len(), TILESETS.len());
    assert_eq!(
        tilesets
            .sets
            .iter()
            .map(|row| row.key)
            .collect::<Vec<TilesetId>>(),
        TILESETS
    );
    for row in tilesets.sets.iter() {
        let id = row.key;
        let tileset = &row.value;
        assert_ne!(tileset.sheet.0.len(), 0, "{id:?}");
        assert_ne!(tileset.palettes.rows().next(), None, "{id:?}");
        let expected = if id == BRINSTAR {
            BlockSource::SharedThenOwn
        } else {
            BlockSource::Own
        };
        assert_eq!(tileset.block_source, expected, "{id:?}");
    }
    check_imported_blocks(&tilesets);
}

fn check_imported_blocks(tilesets: &Tilesets) {
    for number in 0..0x400 {
        assert_ne!(
            tilesets.block(BRINSTAR, number),
            None,
            "tilesets.block(BRINSTAR, number) must not be None"
        );
    }
    let first = tilesets.get(CERES).unwrap().looks.first().copied();
    let drawn = tilesets.block(CERES, 0);
    assert_ne!(drawn, None, "the first Ceres block is not drawn");
    assert!(
        drawn == first,
        "the first Ceres block differs from its first look"
    );
}

fn single_block_tileset(look: BlockLook, tile: Tile) -> Tileset {
    Tileset {
        sheet: TileSheet(Vec::from([tile])),
        looks: Vec::from([look]),
        palettes: PaletteSet::from(Vec::from([[0; ROW_COLOURS]])),
        block_source: BlockSource::Own,
    }
}

fn marked_tile() -> Tile {
    let blank = [0; 8];
    let marked = [0, 0, 0, 0, 0, 15, 0, 0];
    Tile([blank, blank, marked, blank, blank, blank, blank, blank])
}

#[test]
fn tilesets_come_back_from_the_content_codec_as_they_went_in() {
    let tile = marked_tile();
    let cell = Cell {
        tile: TileRef(0x3ff),
        palette: PaletteRow(7),
        priority: BackgroundPriority::Front,
        flip_x: AxisFlip::Normal,
        flip_y: AxisFlip::Reversed,
    };
    let look = BlockLook::from_cells([cell, cell, cell, cell]);
    let palette = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x801f];
    let tilesets = Tilesets {
        shared: SharedElements {
            looks: Vec::from([look]),
        },
        sets: types::keyed::Table::new(Vec::from([
            types::keyed::Row {
                key: BRINSTAR,
                value: single_block_tileset(look, Tile::default()),
            },
            types::keyed::Row {
                key: CERES,
                value: Tileset {
                    sheet: TileSheet(Vec::from([tile, Tile::default()])),
                    looks: Vec::from([BlockLook::default(), look]),
                    palettes: PaletteSet::from(Vec::from([palette])),
                    block_source: BlockSource::SharedThenOwn,
                },
            },
        ]))
        .unwrap(),
    };
    let encoding = canonical::try_to_bytes(&tilesets).unwrap();
    assert_eq!(canonical::from_bytes(&encoding), Ok(tilesets));
}

#[test]
fn a_tileset_palette_keeps_the_ignored_bits_in_its_exact_words_and_codec() {
    let words: [u16; ROW_COLOURS] = std::array::from_fn(exact_word);
    let bytes: Vec<u8> = words.into_iter().flat_map(u16::to_le_bytes).collect();
    let palette = palettes(&bytes).unwrap();
    let expected: [Colour; ROW_COLOURS] = std::array::from_fn(stored_colour);
    assert_eq!(palette.rows().next().unwrap().0, expected);
    assert_eq!(palette.words().collect::<Vec<_>>(), [words]);
    let encoded = canonical::try_to_bytes(&palette).unwrap();
    let restored: PaletteSet = canonical::from_bytes(&encoded).unwrap();
    assert_eq!(restored.words().collect::<Vec<_>>(), [words]);
}

const LAST_COLOUR: usize = ROW_COLOURS - 1;

const fn exact_word(index: usize) -> u16 {
    match index {
        2 => 0xda93,
        LAST_COLOUR => 0x801f,
        _ => 0x001f,
    }
}

fn stored_colour(index: usize) -> Colour {
    match index {
        2 => Colour::new(0x5a93).unwrap(),
        _ => Colour::new(0x001f).unwrap(),
    }
}
