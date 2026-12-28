use crate::rom::Lorom;
use data::assets::start::StartKey;
use data::assets::world::{doorways::FALLING_TILE_TO_ELEVATOR, rooms::CERES_ELEVATOR_ROOM};
use data::room::Area;
use types::NamedStart;

fn put(image: &mut [u8], at: usize, words: &[u16]) {
    let (chunks, _) = image[at..].as_chunks_mut::<2>();
    for (slot, word) in chunks.iter_mut().zip(words) {
        slot.copy_from_slice(&word.to_le_bytes());
    }
}

#[test]
fn the_new_games_colour_row_is_her_row_of_sixteen_words() {
    let mut image = vec![0_u8; 0x0d_0200];
    let row: Vec<u16> = (0x0100..0x0110).collect();
    put(&mut image, 0x0d_0180, &row);
    let start = super::import(Lorom::new(&image)).unwrap();
    assert_eq!(start.her_row.0[3].bits(), 0x0103);
    assert_eq!(
        super::import(Lorom::new(&image[..0x4000]))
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

fn lists(counts: [u16; 8]) -> Vec<u8> {
    let mut image = vec![0_u8; 0x8000];
    let mut first = FIRST;
    let mut pointers = Vec::new();
    for (area, count) in (0_u16..).zip(counts) {
        pointers.push(first);
        for number in 0..count {
            let at = usize::from(
                first
                    .wrapping_sub(FIRST)
                    .wrapping_add(number.wrapping_mul(ENTRY)),
            );
            let door = encoded_door(number);
            put(
                &mut image,
                LIST.wrapping_add(at),
                &[
                    0x9000 | (area << 8) | number,
                    door,
                    0,
                    number << 8,
                    area << 8,
                    0x48,
                    0x10,
                ],
            );
        }
        first = first.wrapping_add(count.wrapping_mul(ENTRY));
    }
    put(&mut image, AREAS, &pointers);
    image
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
    let landing = starts.named(NamedStart::LandingSite).unwrap();
    assert_eq!(
        landing.key,
        StartKey {
            area: Area::Crateria,
            number: 0x12
        }
    );
    assert_eq!(landing.room, None);
    assert_eq!(landing.doorway, None);
    assert_eq!(landing.view, (0x1200, 0));
    assert_eq!(landing.her, (0x1200 + 0x80 + 0x10, 0x48));
    let station = starts.named(NamedStart::StationStart).unwrap();
    assert_eq!(station.room, None);
    assert_eq!(station.view, (0, 0x0600));
    let second = starts
        .place(StartKey {
            area: Area::Ceres,
            number: 1,
        })
        .unwrap();
    assert_eq!(second.doorway, None);
}

#[test]
fn a_list_that_is_not_whole_entries_or_has_no_end_is_refused() {
    let mut image = lists([0x13, 1, 2, 1, 1, 1, 2, 3]);
    put(&mut image, 0x44b7, &[0xd10b]);
    assert_eq!(
        super::starts(Lorom::new(&image))
            .err()
            .map(|error| error.why),
        Some(super::Why::Layout)
    );
    let mut changed_image = lists([0x13, 1, 2, 1, 1, 1, 2, 3]);
    put(&mut changed_image, 0x44c3, &[FIRST]);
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
    assert_eq!(station.doorway, Some(FALLING_TILE_TO_ELEVATOR));
    assert_eq!(station.view, (0, 0));
    assert_eq!(station.her, (128, 72));
    let landing = starts.named(NamedStart::LandingSite).unwrap();
    assert_eq!(landing.room, None);
    assert_eq!(landing.doorway, None);
    assert_eq!(landing.view, (0x0400, 0));
    assert_eq!(landing.her, (0x0480, 0x0080));
}

#[test]
fn beam_source_must_match_the_published_transfer() {
    let mut image = vec![0; 0x10_0000];
    let pointer = super::RomAddress::new(0x90, 0xc3b1);
    crate::rom::write_test_words(&mut image, pointer, &[0xf200]);
    assert!(matches!(
        super::beam_tiles(Lorom::new(&image)),
        Ok(sheet) if data::assets::landing_site::BEAM_LAYOUT.accepts(&sheet)
    ));
    crate::rom::write_test_words(&mut image, pointer, &[0x8100]);
    let error = super::beam_tiles(Lorom::new(&image)).unwrap_err();
    assert_eq!(error.why, super::Why::Layout);
}
