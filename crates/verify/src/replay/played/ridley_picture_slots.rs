//! Record qualification of production's picture of Ridley in one carried run of his room: the
//! slots the native writer trace gives his body and the door he draws, in the prepared and the
//! physical OAM, the door's shaken cuts included. The run reaches each cut through
//! production's own picture, so the views, the door beside him, the shakes and his clock it
//! reads are the adapter's.

use super::{Run, Stop, appearance, connected, movement, open_rows, read_lock, seed_controller};
use crate::replay::landing_site;
use game::state::video::Oam;

const ROW: &str = "chain-any-0006-E0B5";
/// His body's slots, `(cut, first, count)`, from the native writer trace. Cuts 675 and 867,
/// which the deleted exact test also read, are on the hurt half of his flash: production's
/// picture input holds him unhurt (no producer of her shots on him, #995), so they are left out.
const BODY: [(u64, usize, usize); 11] = [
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
];
/// The door's eight entries, `(cut, native first slot, production's first slot)`; at 1263 and
/// 1264 the station's shake moves it 1 and 4 px left. From 1262 the native picture holds the
/// flyby's sprites ahead of the door, which production's picture doesn't draw, so production's
/// door starts at slot 0 there and only its entries, not its slots, are compared.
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
    let content = connected::Content {
        appearance: appearance::Content::from_rom(&movement.rom).unwrap(),
        movement,
    };
    let seed = rows.record(0).unwrap();
    let mut run = Run::from_record(&seed, &content, &sources.rom, &witnesses).unwrap();
    let controller = seed_controller(&seed).unwrap();
    let wanted =
        |cut| BODY.iter().any(|body| body.0 == cut) || DOOR.iter().any(|door| door.0 == cut);
    let mut pictures = Vec::new();
    let (held, stop) = run
        .witness_through(&mut rows, seed, controller, 1..=LAST, |run, cut, _| {
            if wanted(cut) {
                let video = &run.state.room_video.video;
                pictures.push((cut, video.batch.oam, video.memory.oam));
            }
            Ok(())
        })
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
        for (slot, our) in (first..first + count).zip(ours..) {
            if !prepared_matches(image, prepared, slot, our) {
                wrong.push(format!("{what} prepared cut {cut} slot {slot}"));
            }
            if low(physical, our) != low(&native, slot)
                || high(physical, our) != high(&native, slot)
            {
                wrong.push(format!("{what} physical cut {cut} slot {slot}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The record's prepared entry at `slot` against production's at `ours`.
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
