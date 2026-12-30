#[cfg(test)]
use crate::replay::Outcome;
use crate::replay::played::rows::Playback;
use crate::replay::played::{Collected, ReplayStop, Witness, WitnessedCut};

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
const DOOR: [SlotSpan; 6] = [
    SlotSpan::door(7, 5, 5),
    SlotSpan::door(682, 59, 59),
    SlotSpan::door(702, 58, 58),
    SlotSpan::door(1262, 42, 0),
    SlotSpan::door(1263, 39, 0),
    SlotSpan::door(1264, 41, 0),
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
    const fn door(cut: u64, native_first: usize, played_first: usize) -> Self {
        Self {
            cut,
            native_first,
            played_first,
            count: DOOR_PIECES,
            part: PicturePart::Door,
        }
    }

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
    let Collected {
        replay: ReplayStop { held, stop },
        value: pictures,
    } = run
        .witness_through(
            &mut rows,
            Witness {
                playback: Playback::new(seed, controller, 1..=LAST),
                value: Vec::new(),
            },
            capture_drawn,
        )
        .unwrap();
    assert_eq!(ReplayStop { held, stop }, ReplayStop::expected_end(LAST));
    let wrong: Vec<String> = BODY
        .iter()
        .chain(&DOOR)
        .flat_map(|span| span_differences(&mut rows, span, &pictures))
        .collect();
    assert_eq!(wrong, Vec::<String>::new());
}

fn capture_drawn(
    mut pictures: Vec<CapturedPicture>,
    current: &Run<'_>,
    WitnessedCut { cut, .. }: WitnessedCut,
) -> Result<Vec<CapturedPicture>, Outcome> {
    if is_drawn_cut(cut) {
        let video = &current.view()?.video.video;
        pictures.push(CapturedPicture {
            cut,
            prepared: video.batch.oam,
            physical: video.memory.oam,
        });
    }
    Ok(pictures)
}

fn span_differences(
    rows: &mut super::rows::Rows,
    span: &SlotSpan,
    pictures: &[CapturedPicture],
) -> Vec<String> {
    let record = rows.record(span.cut).unwrap();
    let picture = pictures
        .iter()
        .find(|picture| picture.cut == span.cut)
        .unwrap();
    let native = landing_site::oam(&record).unwrap();
    let image = record.wram.get(0x0370..0x0590).expect("native shadow OAM");
    slot_differences(span, image, picture, &native)
}

fn slot_differences(
    span: &SlotSpan,
    image: &[u8],
    picture: &CapturedPicture,
    native: &Oam,
) -> Vec<String> {
    let label = match span.part {
        PicturePart::Body => "body",
        PicturePart::Door => "door",
    };
    let check = SlotCheck {
        image,
        picture,
        native,
        label,
        cut: span.cut,
    };
    (0..span.count)
        .flat_map(|offset| {
            check.differences(
                span.native_first.strict_add(offset),
                span.played_first.strict_add(offset),
            )
        })
        .collect()
}

struct SlotCheck<'picture> {
    image: &'picture [u8],
    picture: &'picture CapturedPicture,
    native: &'picture Oam,
    label: &'picture str,
    cut: u64,
}

impl SlotCheck<'_> {
    fn differences(&self, slot: usize, our: usize) -> impl Iterator<Item = String> {
        let Self {
            image,
            picture,
            native,
            label,
            cut,
        } = self;
        let prepared = if is_prepared_match(image, &picture.prepared, slot, our) {
            None
        } else {
            Some(format!("{label} prepared cut {cut} slot {slot}"))
        };
        let physical = if low(&picture.physical, our) == low(native, slot)
            && high(&picture.physical, our) == high(native, slot)
        {
            None
        } else {
            Some(format!("{label} physical cut {cut} slot {slot}"))
        };
        [prepared, physical].into_iter().flatten()
    }
}

fn is_prepared_match(image: &[u8], oam: &Oam, slot: usize, ours: usize) -> bool {
    let offset = slot.wrapping_mul(4);
    let high_table = 512_usize.wrapping_add(slot / 4);
    image.get(offset..offset.wrapping_add(4)) == Some(low(oam, ours).as_slice())
        && image.get(high_table).map(|&byte| bits(byte, slot)) == Some(high(oam, ours))
}

fn low(picture: &Oam, slot: usize) -> [u8; 4] {
    let entry = picture.low.get(slot).copied().expect("a low OAM slot");
    [entry.x, entry.y, entry.tile, entry.attributes]
}

fn high(picture: &Oam, slot: usize) -> u8 {
    bits(
        picture
            .high
            .get(slot / 4)
            .copied()
            .expect("a high OAM byte"),
        slot,
    )
}

fn bits(byte: u8, slot: usize) -> u8 {
    (byte >> (slot % 4).wrapping_mul(2)) & 3
}

fn is_drawn_cut(cut: u64) -> bool {
    BODY.iter().any(|span| span.cut == cut) || DOOR.iter().any(|span| span.cut == cut)
}
