use crate::replay::played::rows::Playback;

use super::{Run, Stop, appearance, movement, open_rows, ordinary, read_lock, seed_controller};
use crate::replay::landing_site;
use game::state::video::Oam;

const ROW: &str = "chain-any-0006-E0B5";
const BODY: [(u64, usize, usize); 12] = [
    (577, 22, 26),
    (682, 25, 29),
    (702, 24, 29),
    (866, 21, 26),
    (870, 15, 25),
    (874, 15, 25),
    (879, 13, 25),
    (880, 14, 25),
    (881, 10, 25),
    (1027, 7, 26),
    (1028, 17, 26),
    (1083, 14, 12),
];
const DOOR: [(u64, usize, usize); 6] = [
    (7, 5, 5),
    (682, 59, 59),
    (702, 58, 58),
    (1262, 42, 0),
    (1263, 39, 0),
    (1264, 41, 0),
];
const DOOR_PIECES: usize = 8;
const LAST: u64 = 1264;

#[test]
#[ignore = "pinned record cache and player ROM"]
fn ridley_body_and_door_take_the_native_slots() {
    let sources = super::tests::sources();
    let lock = read_lock(&sources).unwrap();
    let mut rows = open_rows(&sources, &lock, ROW).unwrap();
    let witnesses = rows.witnesses().unwrap();
    let movement = movement::Content::load(&sources.rom).unwrap();
    let content = ordinary::Content {
        appearance: appearance::Content::from_rom(&movement.rom).unwrap(),
        movement,
    };
    let seed = rows.record(0).unwrap();
    let mut run = Run::from_record(&seed, &content, &witnesses).unwrap();
    let controller = seed_controller(&seed).unwrap();
    let wanted =
        |cut| BODY.iter().any(|body| body.0 == cut) || DOOR.iter().any(|door| door.0 == cut);
    let mut pictures = Vec::new();
    let (held, stop) = run
        .witness_through(
            &mut rows,
            Playback::new(seed, controller, 1..=LAST),
            |run, cut, _| {
                if wanted(cut) {
                    let video = &run.view().unwrap().video.video;
                    pictures.push((cut, video.batch.oam, video.memory.oam));
                }
                Ok(())
            },
        )
        .unwrap();
    assert_eq!((held, stop), (LAST, Stop::End));
    let slots = BODY
        .iter()
        .map(|&(cut, first, count)| (cut, first, first, count, "body"))
        .chain(
            DOOR.iter()
                .map(|&(cut, native, ours)| (cut, native, ours, DOOR_PIECES, "door")),
        );
    let mut wrong = Vec::new();
    for (cut, first, ours, count, what) in slots {
        let record = rows.record(cut).unwrap();
        let (_, prepared, physical) = pictures.iter().find(|picture| picture.0 == cut).unwrap();
        let native = landing_site::oam(&record).unwrap();
        let image = &record.wram[0x0370..0x0590];
        wrong.extend(slot_differences(
            (what, cut),
            image,
            (prepared, physical, &native),
            (first..first + count).zip(ours..),
        ));
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

fn slot_differences(
    (what, cut): (&str, u64),
    image: &[u8],
    (prepared, physical, native): (&Oam, &Oam, &Oam),
    slots: impl IntoIterator<Item = (usize, usize)>,
) -> Vec<String> {
    let mut wrong = Vec::new();
    for (slot, our) in slots {
        if !prepared_matches(image, prepared, slot, our) {
            wrong.push(format!("{what} prepared cut {cut} slot {slot}"));
        }
        if low(physical, our) != low(native, slot) || high(physical, our) != high(native, slot) {
            wrong.push(format!("{what} physical cut {cut} slot {slot}"));
        }
    }
    wrong
}

fn prepared_matches(image: &[u8], oam: &Oam, slot: usize, ours: usize) -> bool {
    let offset = slot.wrapping_mul(4);
    let high_table = 512_usize.wrapping_add(slot / 4);
    image[offset..offset.wrapping_add(4)] == low(oam, ours)
        && bits(image[high_table], slot) == high(oam, ours)
}

fn low(picture: &Oam, slot: usize) -> [u8; 4] {
    let entry = picture.low[slot];
    [entry.x, entry.y, entry.tile, entry.attributes]
}

fn high(picture: &Oam, slot: usize) -> u8 {
    bits(picture.high[slot / 4], slot)
}

fn bits(byte: u8, slot: usize) -> u8 {
    (byte >> (slot % 4).wrapping_mul(2)) & 3
}
