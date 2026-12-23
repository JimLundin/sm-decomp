#[cfg(test)]
use crate::replay::played::ReplayStop;
use crate::replay::played::rows::Playback;

use super::{Run, open_rows, ordinary, read_lock, seed_controller};
use crate::replay::landing_site;
use game::state::video::Oam;

const ROW: &str = "chain-any-0006-E0B5";
const BODY: [SlotSpan; 12] = [
    SlotSpan::body(577, 22..48),
    SlotSpan::body(682, 25..54),
    SlotSpan::body(702, 24..53),
    SlotSpan::body(866, 21..47),
    SlotSpan::body(870, 15..40),
    SlotSpan::body(874, 15..40),
    SlotSpan::body(879, 13..38),
    SlotSpan::body(880, 14..39),
    SlotSpan::body(881, 10..35),
    SlotSpan::body(1027, 7..33),
    SlotSpan::body(1028, 17..43),
    SlotSpan::body(1083, 14..26),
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

struct CapturedPicture {
    cut: u64,
    prepared: Oam,
    physical: Oam,
}

enum PicturePart {
    Body,
    Door,
}

struct SlotSpan {
    cut: u64,
    native_first: usize,
    played_first: usize,
    count: usize,
    part: PicturePart,
}

impl SlotSpan {
    const fn body(cut: u64, slots: core::ops::Range<usize>) -> Self {
        Self {
            cut,
            native_first: slots.start,
            played_first: slots.start,
            count: slots.end.strict_sub(slots.start),
            part: PicturePart::Body,
        }
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn ridley_body_and_door_take_the_native_slots() {
    let sources = super::tests::sources();
    let lock = read_lock(&sources).unwrap();
    let mut rows = open_rows(&sources, &lock, ROW).unwrap();
    let witnesses = rows.witnesses().unwrap();
    let content = ordinary::Content::load(&sources.rom).unwrap();
    let seed = rows.record(0).unwrap();
    let mut run = Run::from_record(&seed, &content, &witnesses).unwrap();
    let controller = seed_controller(&seed).unwrap();
    let wanted = |cut| {
        BODY.iter().any(|span| span.cut == cut)
            || DOOR.iter().any(|&(door_cut, _, _)| door_cut == cut)
    };
    let mut pictures = Vec::new();
    let ReplayStop { held, stop } = run
        .witness_through(
            &mut rows,
            Playback::new(seed, controller, 1..=LAST),
            |current, cut, _| {
                if wanted(cut) {
                    let video = &current.view().unwrap().video.video;
                    pictures.push(CapturedPicture {
                        cut,
                        prepared: video.batch.oam,
                        physical: video.memory.oam,
                    });
                }
                Ok(())
            },
        )
        .unwrap();
    assert_eq!(ReplayStop { held, stop }, ReplayStop::expected_end(LAST));
    let slots =
        BODY.into_iter().chain(
            DOOR.iter()
                .map(|&(cut, native_first, played_first)| SlotSpan {
                    cut,
                    native_first,
                    played_first,
                    count: DOOR_PIECES,
                    part: PicturePart::Door,
                }),
        );
    let mut wrong = Vec::new();
    for span in slots {
        let record = rows.record(span.cut).unwrap();
        let picture = pictures
            .iter()
            .find(|picture| picture.cut == span.cut)
            .unwrap();
        let native = landing_site::oam(&record).unwrap();
        let image = &record.wram[0x0370..0x0590];
        wrong.extend(slot_differences(span, image, picture, &native));
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

fn slot_differences(
    span: SlotSpan,
    image: &[u8],
    picture: &CapturedPicture,
    native: &Oam,
) -> Vec<String> {
    let SlotSpan {
        cut,
        native_first,
        played_first,
        count,
        part,
    } = span;
    let label = match part {
        PicturePart::Body => "body",
        PicturePart::Door => "door",
    };
    let mut wrong = Vec::new();
    for (slot, our) in (native_first..native_first.strict_add(count)).zip(played_first..) {
        if !prepared_matches(image, &picture.prepared, slot, our) {
            wrong.push(format!("{label} prepared cut {cut} slot {slot}"));
        }
        if low(&picture.physical, our) != low(native, slot)
            || high(&picture.physical, our) != high(native, slot)
        {
            wrong.push(format!("{label} physical cut {cut} slot {slot}"));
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
