#![cfg(test)]

use super::rows::RowLocation;
use super::{colours, seed_controller};
use crate::replay::landing_site;
use game::production::RoomSnapshot;

#[test]
#[ignore = "pinned record cache and player ROM"]
fn arrival_writes_the_first_oam_word_and_publishes_the_room_palette() {
    let row = "any-ceres-arrival";
    let fixture = super::tests::RoomFixture::load().unwrap();
    let (mut run, mut rows, seed) = fixture.start(row, 0).unwrap();
    let mut controller = seed_controller(&seed).unwrap();
    let carried = landing_site::oam(&seed).unwrap();
    run.edit_room(|RoomSnapshot { video: room, .. }| {
        room.video.batch.oam = carried;
        room.video.memory.oam = carried;
    });
    let mut previous = seed;
    for cut in 1..=222 {
        let current = rows.record(cut).unwrap();
        let _ = run
            .step(&super::rows::Turn {
                controller,
                previous: &previous,
                current: &current,
                cut,
                place: RowLocation::new(row, cut),
            })
            .unwrap();
        let video = &run.view().unwrap().video.video;
        if cut <= 192 {
            let native = landing_site::oam(&current).unwrap();
            let physical_matches = video.memory.oam == native;
            let prepared_retained = video.batch.oam == carried;
            assert!(physical_matches, "physical OAM at cut {cut}");
            assert!(prepared_retained, "prepared OAM at cut {cut}");
        }
        if cut >= 192 {
            assert_room_palette(cut, video, &current);
        }
        controller = controller.read(&current);
        previous = current;
    }
}

fn assert_room_palette(
    cut: u64,
    video: &game::state::video::Video,
    current: &oracle_record::FrameRecord,
) {
    use game::state::video::CGRAM_COLOURS;

    const PREPARED_PALETTE_START: usize = 0xc000;
    const COLOUR_BYTES: usize = size_of::<u16>();
    const PREPARED_PALETTE_END: usize = PREPARED_PALETTE_START + CGRAM_COLOURS * COLOUR_BYTES;

    let prepared_bytes = current
        .wram
        .get(PREPARED_PALETTE_START..PREPARED_PALETTE_END);
    assert_ne!(
        prepared_bytes, None,
        "cut {cut} prepared palette is incomplete"
    );
    let (prepared_words, _) = prepared_bytes.unwrap().as_chunks::<COLOUR_BYTES>();
    let prepared = prepared_words
        .first_chunk::<CGRAM_COLOURS>()
        .expect("checked prepared palette extent");
    let physical: Option<&[u16; CGRAM_COLOURS]> = current.cgram.as_ref().try_into().ok();
    assert_ne!(
        physical, None,
        "cut {cut} physical palette has the wrong extent"
    );
    check_physical_palette(cut, video, physical.unwrap());
    check_prepared_palette(cut, video, prepared);
}

fn check_physical_palette(
    cut: u64,
    video: &game::state::video::Video,
    physical: &[u16; game::state::video::CGRAM_COLOURS],
) {
    for (slot, (actual, &expected)) in video.memory.cgram.iter().zip(physical).enumerate() {
        if colours::is_slot_shown(slot) {
            assert!(
                *actual == game::state::video::CgramWord(expected),
                "cut {cut} physical palette at slot {slot}"
            );
        }
    }
}

fn check_prepared_palette(
    cut: u64,
    video: &game::state::video::Video,
    prepared: &[[u8; 2]; game::state::video::CGRAM_COLOURS],
) {
    for (slot, (actual, &expected)) in video.batch.cgram.iter().zip(prepared).enumerate() {
        if colours::is_slot_shown(slot) {
            assert!(
                *actual == game::state::video::CgramWord(u16::from_le_bytes(expected)),
                "cut {cut} prepared palette at slot {slot}"
            );
        }
    }
}
