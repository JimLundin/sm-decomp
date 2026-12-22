use super::*;
use sound::{MusicSet, MusicTrack, MusicTrackSelection};

fn restore(wram: &[u8], upload: SetUpload) -> MusicRequestState {
    bank()
        .unwrap()
        .restore(read_state(wram, upload).unwrap())
        .unwrap()
}

#[test]
fn the_bank_reads_back_the_numbers_it_writes() {
    let mut wram = Vec::from_iter(std::iter::repeat_n(0_u8, 0x0800));
    let _ = wram.splice(0x07f3..0x07f7, [0x2d, 0, 0x07, 0]);
    let reply = super::reply(&wram).unwrap();
    assert!(!reply.waiting.is_waiting());
    assert_eq!(reply.set, Some(MusicSet::CERES));
    assert_eq!(reply.track, track_at(7).unwrap());
    assert_eq!(
        super::entry(&MusicChange::Track(MusicTrack::ESCAPE)),
        Some(0x0007)
    );
    assert_eq!(
        super::entry(&MusicChange::Set(MusicSet::CERES)),
        Some(0xff2d)
    );
    assert_eq!(super::entry(&MusicChange::Silence), Some(0));
}

#[test]
fn a_shared_track_is_named_in_any_set() {
    let mut wram = Vec::from_iter(std::iter::repeat_n(0_u8, 0x0800));
    let _ = wram.splice(0x07f3..0x07f7, [0x2d, 0, 0x03, 0]);
    let reply = super::reply(&wram).unwrap();
    assert_eq!(
        reply.track,
        MusicHeard::Track(MusicTrackSelection::Shared(MusicTrack::new(
            std::borrow::Cow::Borrowed("elevator")
        )))
    );
    let _ = wram.splice(0x07f5..0x07f7, [0x08, 0]);
    let observed_reply = super::reply(&wram).unwrap();
    assert_eq!(observed_reply.track, track_at(8).unwrap());
}

#[test]
fn queued_room_changes_keep_write_order_across_the_ring() {
    let mut previous = Vec::from_iter(std::iter::repeat_n(0_u8, 0x0800));
    previous[0x0639] = 14;
    let mut current = previous.clone();
    current[0x0639] = 6;
    current[0x0627..0x0629].copy_from_slice(&0_u16.to_le_bytes());
    current[0x0619..0x061b].copy_from_slice(&0xff2d_u16.to_le_bytes());
    current[0x061b..0x061d].copy_from_slice(&0x0007_u16.to_le_bytes());
    current[0x061d..0x061f].copy_from_slice(&0x0080_u16.to_le_bytes());
    assert_eq!(
        queued_since(&previous, &current).unwrap(),
        [[0, 0], [0xff2d, 0], [7, 0], [0x80, 0]]
    );
    assert_eq!(
        queued_since(&current, &current).unwrap(),
        Vec::<[u16; 2]>::new()
    );
    let mut request = MusicRequest::stop();
    assert_eq!(room_words(&request).unwrap(), [0, 8]);
    request.admission = sound::MusicAdmission::KeepAtSeven;
    assert_eq!(room_words(&request).unwrap(), [0x80, 8]);
}

#[test]
fn invented_names_and_room_silence_are_invalid_active_choices() {
    let mut wram = vec![0; 0x800];
    wram[CURRENT_TRACK] = 0x80;
    assert!(reply(&wram).is_err());
    wram[CURRENT_TRACK] = 9;
    wram[CURRENT_SET] = 0x2e;
    assert!(reply(&wram).is_err());
    wram[CURRENT_SET] = 0x2d;
    assert_eq!(reply(&wram).unwrap().track, track_at(9).unwrap());
    assert!(
        words(&MusicRequest::usual(MusicChange::Track(MusicTrack::new(
            "invented".into()
        ))))
        .is_err()
    );
}

#[test]
fn a_saved_countdown_keeps_the_active_command_and_waiting_order() {
    let mut wram = vec![0; 0x800];
    wram[START] = 14;
    wram[NEXT] = 2;
    wram[ACTIVE] = 7;
    wram[REMAINING] = 3;
    wram[COMMANDS + 14] = 7;
    wram[DELAYS + 14] = 8;
    wram[DELAYS] = 14;
    wram[COMMANDS] = 5;
    wram[HOLD] = 4;
    let mut state = restore(&wram, SetUpload::Idle);
    assert!(state.reply().waiting.is_waiting());
    assert_eq!(state.checkpoint().hold.get(), 4);
    assert_eq!(state.checkpoint().waiting.len(), 1);
    for _ in 0..3 {
        let _ = state.service();
    }
    assert_eq!(state.reply().track, track_at(7).unwrap());
    for _ in 0..14 {
        let _ = state.service();
    }
    assert_eq!(state.reply().track, track_at(5).unwrap());
    assert!(!state.reply().waiting.is_waiting());
    for (offset, value) in [
        (START, 1),
        (NEXT, 16),
        (DELAYS, 7),
        (DELAYS + 14, 0),
        (HOLD, 9),
    ] {
        let mut bad = wram.clone();
        bad[offset] = value;
        assert!(read_state(&bad, SetUpload::Idle).is_err());
    }
    assert!(read_state(&wram, SetUpload::InProgress).is_err());
}

#[test]
fn a_pending_set_load_is_distinct_from_a_queued_set() {
    let mut wram = vec![0; 0x800];
    wram[NEXT] = 2;
    wram[CURRENT_SET] = 0x2d;
    wram[COMMANDS..COMMANDS + 2].copy_from_slice(&0xff2d_u16.to_le_bytes());
    wram[ACTIVE..ACTIVE + 2].copy_from_slice(&0xff2d_u16.to_le_bytes());
    wram[DELAYS] = 8;
    assert_eq!(
        restore(&wram, SetUpload::InProgress).set_loading(),
        Some(&MusicSet::CERES)
    );
    assert_eq!(restore(&wram, SetUpload::Idle).set_loading(), None);
    wram[NEXT] = 0;
    let stranded = restore(&wram, SetUpload::Idle);
    assert_eq!(stranded.checkpoint().left_behind.get(), 1);
    assert!(stranded.reply().waiting.is_waiting());
    assert!(read_state(&wram, SetUpload::InProgress).is_err());
}
