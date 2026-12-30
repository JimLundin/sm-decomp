use super::{Depth, sheet};
use crate::reader::{Reader, Refused, RomAddress, Why};
use crate::rom::{Lorom, TestPatch, blank_image};
use data::assets::art::ROW_COLOURS;

const START: RomAddress = RomAddress::new(0, 0x8000);

#[test]
fn a_model_palette_refuses_a_colour_word_wider_than_15_bits() {
    let bytes = blank_image(ROW_COLOURS * 2, &[TestPatch::bytes(1, &[0x80])]);
    let read = Reader::new(Lorom::new(&bytes), "test palette");
    assert_eq!(
        read.palette(START),
        Err(Refused::new("test palette", Why::Range))
    );
}

#[test]
fn sheets_read_two_plane_tiles_and_mode_7_pixels_in_picture_order() {
    const PLANE_ZERO: u8 = 0x80;
    const PLANE_ONE: u8 = 0x40;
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
    let planar = low_rows.as_flattened();
    let read = Reader::new(Lorom::new(planar), "test planar tile");
    let picture = read.sheet(START, Depth::Two, 1).unwrap();
    assert_eq!(
        picture.0.first().expect("a planar tile").0[0],
        [1, 2, 0, 0, 0, 0, 0, 0]
    );
    assert_eq!(
        read.sheet(START, Depth::Four, 1),
        Err(read.refused(Why::Outside))
    );

    let chunky: Vec<u8> = (0..64).collect();
    let chunky_reader = Reader::new(Lorom::new(&chunky), "test Mode 7 tile");
    let chunky_picture = chunky_reader.sheet(START, Depth::Eight, 1).unwrap();
    assert_eq!(
        chunky_picture.0.first().expect("a Mode 7 tile").0[0],
        [0, 1, 2, 3, 4, 5, 6, 7]
    );
    assert_eq!(
        chunky_picture.0.first().expect("a Mode 7 tile").0[7],
        [56, 57, 58, 59, 60, 61, 62, 63]
    );
}

const fn whole_tiles(size: usize, tile_bytes: usize) -> Option<usize> {
    if size.is_multiple_of(tile_bytes) {
        size.checked_div(tile_bytes)
    } else {
        None
    }
}

#[test]
fn sheets_accept_only_whole_tiles_at_each_depth() {
    let bytes = [0; 128];
    for (depth, tile_bytes) in [(Depth::Two, 16), (Depth::Four, 32), (Depth::Eight, 64)] {
        for size in 0..=bytes.len() {
            assert_eq!(
                sheet(bytes.get(..size).expect("a prefix"), depth).map(|tiles| tiles.0.len()),
                whole_tiles(size, tile_bytes),
            );
        }
    }
}
