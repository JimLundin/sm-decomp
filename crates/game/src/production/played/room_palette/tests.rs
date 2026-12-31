use crate::production::played::tests::{content, passing, quiet_snapshot, rules, state};
use crate::production::played::{Progress, RoomDisplay, RoomVideo};
use crate::production::played::{Rules, passage::Timing};
use crate::production::{AdmissionFault, RoomAdmission};
use crate::state::video::CgramWord;
use render::{Colour, Palette};
use rooms::doors::PassagePublication;

fn solid(channels: [u16; 3]) -> Palette {
    Palette(std::array::repeat(Colour::from_channels(channels)))
}

fn held_timing() -> Timing {
    let prepared = passing();
    Timing {
        publishes: PassagePublication::Held,
        ..prepared.timing
    }
}

#[test]
fn a_hold_before_the_first_publication_keeps_the_incoming_image() {
    let mut room = state(Vec::new());
    let mut video = RoomVideo::default();
    let incoming = std::array::repeat(CgramWord(7));
    video.video.memory.show_colours(incoming);
    let held = held_timing();
    room.palette.show(solid([1, 2, 3]));
    room.prepare_room_palette(&mut video, held, RoomDisplay::Encode);
    assert_eq!(video.published_palette, None);
    assert_eq!(video.video.memory.cgram, incoming);
    assert_eq!(
        video.video.batch.cgram,
        room.palette.current.bits().map(CgramWord)
    );
}

#[test]
fn discarded_publication_survives_a_held_change_and_an_incompatible_restore() {
    let mut room = state(Vec::new());
    let mut video = RoomVideo::default();
    let first = solid([2, 3, 4]);
    let next = solid([4, 3, 2]);
    let ready = passing().timing;
    let held = held_timing();
    room.palette.show(first.clone());
    room.prepare_room_palette(&mut video, ready, RoomDisplay::Discard);
    room.palette.show(next.clone());
    room.prepare_room_palette(&mut video, held, RoomDisplay::Discard);
    assert_eq!(video.published_palette.as_ref(), Some(&first));
    assert_eq!(video.video, RoomVideo::default().video);

    let snapshot = quiet_snapshot(&room, &video, &Progress::default());
    let entry = RoomAdmission::new(content(), rules()).unwrap();
    let saved = entry.save(&snapshot).unwrap();
    let other = Rules {
        sprites: render::budget::Rules {
            slots: render::budget::TableSize::new(16).unwrap(),
        },
        ..rules()
    };
    let wrong = RoomAdmission::new(content(), other).unwrap();
    assert_eq!(wrong.restore(&saved), Err(AdmissionFault::RulesChanged));
    let mut restored = entry.restore(&saved).unwrap();
    assert_eq!(restored, snapshot);
    let picture = &mut restored.video;
    restored
        .room
        .prepare_room_palette(picture, held, RoomDisplay::Encode);
    assert_eq!(picture.video.batch.cgram, next.bits().map(CgramWord));
    assert_eq!(picture.video.memory.cgram, first.bits().map(CgramWord));
    restored
        .room
        .prepare_room_palette(picture, ready, RoomDisplay::Encode);
    assert_eq!(picture.published_palette, Some(next.clone()));
    assert_eq!(picture.video.memory.cgram, next.bits().map(CgramWord));
}
