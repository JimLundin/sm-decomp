use crate::rom::{Lorom, TestPatch, blank_image, patched_image};
use data::assets::art::{Tile, TileSheet};
use data::assets::start::StartKey;
use data::assets::world::{doorways::falling_tile, rooms::CERES_ELEVATOR_ROOM};
use data::room::Area;
use types::NamedStart;

fn put(at: usize, words: &[u16]) -> TestPatch {
    TestPatch::file_words(at, words)
}

#[test]
fn the_new_games_colour_row_is_samus_row_of_sixteen_words() {
    let row: Vec<u16> = (0x0100..0x0110).collect();
    let image = blank_image(0x0d_0200, &[put(0x0d_0180, &row)]);
    let start = super::import(Lorom::new(&image)).unwrap();
    assert_eq!(start.samus_row.0[3].bits(), 0x0103);
    assert_eq!(
        super::import(Lorom::new(image.get(..0x4000).expect("a short image")))
            .err()
            .map(|error| error.why),
        Some(super::Why::Outside)
    );
}

const AREAS: usize = 0x44b5;
const LIST: usize = 0x5000;
const FIRST: u16 = 0xd000;
const ENTRY: u16 = 14;

fn encoded_door(number: u16) -> u16 {
    if number == 1 { 0 } else { 0x8800 | number }
}

fn area_first(counts: [u16; 8], area: usize) -> u16 {
    counts.iter().copied().take(area).fold(FIRST, after_entries)
}

fn after_entries(first: u16, count: u16) -> u16 {
    first.wrapping_add(count.wrapping_mul(ENTRY))
}

fn entry(area: u16, first: u16, number: u16) -> TestPatch {
    let at = usize::from(
        first
            .wrapping_sub(FIRST)
            .wrapping_add(number.wrapping_mul(ENTRY)),
    );
    put(
        LIST.wrapping_add(at),
        &[
            0x9000 | (area << 8) | number,
            encoded_door(number),
            0,
            number << 8,
            area << 8,
            0x48,
            0x10,
        ],
    )
}

fn area_entries(counts: [u16; 8], index: usize, count: u16) -> Vec<TestPatch> {
    let first = area_first(counts, index);
    let area = u16::try_from(index).unwrap();
    (0..count)
        .map(|number| entry(area, first, number))
        .collect()
}

fn lists(counts: [u16; 8]) -> Vec<u8> {
    let pointers: Vec<u16> = (0..counts.len())
        .map(|area| area_first(counts, area))
        .collect();
    let patches: Vec<TestPatch> = counts
        .iter()
        .enumerate()
        .flat_map(|(area, &count)| area_entries(counts, area, count))
        .chain([put(AREAS, &pointers)])
        .collect();
    blank_image(0x8000, &patches)
}

#[test]
fn each_area_but_debug_lists_its_start_places_up_to_the_next_list() {
    let image = lists([0x13, 1, 2, 1, 1, 1, 2, 3]);
    let starts = super::starts(Lorom::new(&image)).unwrap();
    assert_eq!(starts.places().len(), 0x13 + 1 + 2 + 1 + 1 + 1 + 2);
    assert_eq!(
        starts
            .places()
            .iter()
            .position(|place| place.key.area == Area::Debug),
        None
    );
    check_landing(&starts);
    let station = starts.named(NamedStart::StationStart).unwrap();
    assert_eq!(station.room, None);
    assert_eq!(station.view, types::Pair { x: 0, y: 0x0600 });
    let second = starts
        .places()
        .get(StartKey {
            area: Area::Ceres,
            number: 1,
        })
        .unwrap();
    assert_eq!(second.doorway, None);
}

fn check_landing(starts: &data::assets::start::Starts) {
    let landing = starts.named(NamedStart::LandingSite).unwrap();
    assert_eq!(
        starts.names().landing,
        StartKey {
            area: Area::Crateria,
            number: 0x12
        }
    );
    assert_eq!(landing.room, None);
    assert_eq!(landing.doorway, None);
    assert_eq!(landing.view, types::Pair { x: 0x1200, y: 0 });
    assert_eq!(
        landing.samus,
        types::Pair {
            x: 0x1200 + 0x80 + 0x10,
            y: 0x48
        }
    );
}

#[test]
fn a_list_that_is_not_whole_entries_or_has_no_end_is_refused() {
    let image = patched_image(
        &lists([0x13, 1, 2, 1, 1, 1, 2, 3]),
        &[put(0x44b7, &[0xd10b])],
    );
    assert_eq!(
        super::starts(Lorom::new(&image))
            .err()
            .map(|error| error.why),
        Some(super::Why::Layout)
    );
    let changed_image = patched_image(
        &lists([0x13, 1, 2, 1, 1, 1, 2, 3]),
        &[put(0x44c3, &[FIRST])],
    );
    assert_eq!(
        super::starts(Lorom::new(&changed_image))
            .err()
            .map(|error| error.why),
        Some(super::Why::Layout)
    );
}

#[test]
fn a_named_start_beyond_its_list_is_refused() {
    let image = lists([0x12, 1, 2, 1, 1, 1, 2, 3]);
    assert_eq!(
        super::starts(Lorom::new(&image))
            .err()
            .map(|error| error.why),
        Some(super::Why::Unknown)
    );
    let alternate_image = lists([0x13, 1, 2, 1, 1, 1, 0, 3]);
    assert_eq!(
        super::starts(Lorom::new(&alternate_image))
            .err()
            .map(|error| error.why),
        Some(super::Why::Layout)
    );
}

#[test]
#[ignore = "requires the player's ROM"]
fn the_named_starts_are_the_landing_site_and_ceres_elevator_shaft() {
    let cartridge = crate::rom::required_rom();
    let starts = super::starts(cartridge.lorom()).unwrap();
    let station = starts.named(NamedStart::StationStart).unwrap();
    assert_eq!(station.room, Some(CERES_ELEVATOR_ROOM));
    assert_eq!(station.doorway, Some(falling_tile::TO_ELEVATOR));
    assert_eq!(station.view, types::Pair { x: 0, y: 0 });
    assert_eq!(station.samus, types::Pair { x: 128, y: 72 });
    let landing = starts.named(NamedStart::LandingSite).unwrap();
    assert_eq!(landing.room, None);
    assert_eq!(landing.doorway, None);
    assert_eq!(landing.view, types::Pair { x: 0x0400, y: 0 });
    assert_eq!(
        landing.samus,
        types::Pair {
            x: 0x0480,
            y: 0x0080
        }
    );
}

#[test]
fn beam_source_must_match_the_published_transfer() {
    let pointer = super::RomAddress::new(0x90, 0xc3b1);
    let image = blank_image(0x10_0000, &[TestPatch::words(pointer, &[0xf200])]);
    assert_eq!(
        super::beam_tiles(Lorom::new(&image)),
        Ok(TileSheet(Vec::from(
            [Tile::default(); data::assets::landing_site::BEAM_TILES]
        )))
    );
    let moved = patched_image(&image, &[TestPatch::words(pointer, &[0x8100])]);
    let error = super::beam_tiles(Lorom::new(&moved)).unwrap_err();
    assert_eq!(error.why, super::Why::Layout);
}
