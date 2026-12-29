use super::{
    ACTIVE, COMMANDS, CURRENT_SET, CURRENT_TRACK, DELAYS, HOLD, NEXT, QueueCommand, QueueEntry,
    REMAINING, START, SetUpload, bank, read_state, reply,
};
use crate::replay::tests::write_word;
use data::assets::music::track_at;
use sound::{
    MusicChange, MusicHeard, MusicRequest, MusicRequestState, MusicSet, MusicTrack,
    MusicTrackSelection, MusicWaiting,
};

fn music_memory() -> Vec<u8> {
    Vec::from_iter(std::iter::repeat_n(0, 0x0800))
}

fn restore(wram: &[u8], upload: SetUpload) -> MusicRequestState {
    bank()
        .unwrap()
        .restore(read_state(wram, upload).unwrap())
        .unwrap()
}

#[test]
fn the_bank_reads_back_the_numbers_it_writes() {
    let mut wram = music_memory();
    write_word(&mut wram, 0x07f3, 0x2d);
    write_word(&mut wram, 0x07f5, 7);
    let reply = super::reply(&wram).unwrap();
    assert_eq!(reply.waiting, MusicWaiting::Ready);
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
    let mut wram = music_memory();
    write_word(&mut wram, 0x07f3, 0x2d);
    write_word(&mut wram, 0x07f5, 3);
    let reply = super::reply(&wram).unwrap();
    assert_eq!(
        reply.track,
        MusicHeard::Track(MusicTrackSelection::Shared(MusicTrack::new(
            std::borrow::Cow::Borrowed("elevator")
        )))
    );
    write_word(&mut wram, 0x07f5, 8);
    let observed_reply = super::reply(&wram).unwrap();
    assert_eq!(observed_reply.track, track_at(8).unwrap());
}

const fn queued(command: u16, passes: u16) -> QueueEntry {
    QueueEntry {
        command: QueueCommand(command),
        passes,
    }
}

const COMMANDS_WITHOUT_PASSES: [QueueEntry; 4] = [
    queued(0, 0),
    queued(0xff2d, 0),
    queued(7, 0),
    queued(0x80, 0),
];

const COMMANDS_WITH_PASSES: [QueueEntry; 4] = [
    queued(0, 8),
    queued(0xff2d, 10),
    queued(7, 268),
    queued(0x80, 14),
];

#[test]
fn queued_room_changes_keep_write_order_across_the_ring() {
    let mut previous = music_memory();
    write_word(&mut previous, 0x0639, 14);
    let mut current = previous.clone();
    write_word(&mut current, 0x0639, 6);
    write_word(&mut current, 0x0627, 0);
    write_word(&mut current, 0x0619, 0xff2d);
    write_word(&mut current, 0x061b, 0x0007);
    write_word(&mut current, 0x061d, 0x0080);
    assert_eq!(
        QueueEntry::appended(&previous, &current).unwrap(),
        COMMANDS_WITHOUT_PASSES
    );

    write_word(&mut current, 0x0637, 8);
    write_word(&mut current, 0x0629, 10);
    write_word(&mut current, 0x062b, 268);
    write_word(&mut current, 0x062d, 14);
    assert_eq!(
        QueueEntry::appended(&previous, &current).unwrap(),
        COMMANDS_WITH_PASSES
    );
    assert_eq!(
        QueueEntry::appended(&current, &current).unwrap(),
        Vec::<QueueEntry>::new()
    );
    let request = MusicRequest::stop();
    assert_eq!(QueueEntry::for_room(&request).unwrap(), queued(0, 8));
    let keep_request = MusicRequest {
        admission: sound::MusicAdmission::KeepAtSeven,
        ..request
    };
    assert_eq!(
        QueueEntry::for_room(&keep_request).unwrap(),
        queued(0x80, 8)
    );
}

#[test]
fn invented_names_and_room_silence_are_invalid_active_choices() {
    let mut wram = music_memory();
    write_word(&mut wram, CURRENT_TRACK, 0x80);
    assert_eq!(reply(&wram).ok().map(|heard| heard.track), None);
    write_word(&mut wram, CURRENT_TRACK, 9);
    write_word(&mut wram, CURRENT_SET, 0x2e);
    assert_eq!(reply(&wram).ok().map(|heard| heard.set), None);
    write_word(&mut wram, CURRENT_SET, 0x2d);
    assert_eq!(reply(&wram).unwrap().track, track_at(9).unwrap());
    assert_eq!(
        QueueEntry::requested(&MusicRequest::usual(MusicChange::Track(MusicTrack::new(
            "invented".into()
        ))))
        .err(),
        Some(crate::replay::data_failure(None, "music offer")),
    );
}

#[test]
fn a_saved_countdown_keeps_the_active_command_and_waiting_order() {
    let wram = saved_countdown();
    check_countdown(restore(&wram, SetUpload::Idle));
    for (offset, value) in [
        (START, 1),
        (NEXT, 16),
        (DELAYS, 7),
        (DELAYS + 14, 0),
        (HOLD, 9),
    ] {
        let mut bad = wram.clone();
        write_word(&mut bad, offset, value);
        assert_eq!(
            read_state(&bad, SetUpload::Idle).err(),
            Some(crate::replay::data_failure(
                None,
                match offset {
                    START | NEXT => "music queue cursor",
                    _ => "music queue state",
                }
            )),
        );
    }
    assert_eq!(
        read_state(&wram, SetUpload::InProgress)
            .ok()
            .map(|saved| saved.active),
        None
    );
}

fn check_countdown(mut state: MusicRequestState) {
    assert_eq!(state.reply().waiting, MusicWaiting::Pending);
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
    assert_eq!(state.reply().waiting, MusicWaiting::Ready);
}

fn saved_countdown() -> Vec<u8> {
    let mut wram = music_memory();
    write_word(&mut wram, START, 14);
    write_word(&mut wram, NEXT, 2);
    write_word(&mut wram, ACTIVE, 7);
    write_word(&mut wram, REMAINING, 3);
    write_word(&mut wram, COMMANDS + 14, 7);
    write_word(&mut wram, DELAYS + 14, 8);
    write_word(&mut wram, DELAYS, 14);
    write_word(&mut wram, COMMANDS, 5);
    write_word(&mut wram, HOLD, 4);
    wram
}

#[test]
fn a_pending_set_load_is_distinct_from_a_queued_set() {
    let mut wram = music_memory();
    write_word(&mut wram, NEXT, 2);
    write_word(&mut wram, CURRENT_SET, 0x2d);
    write_word(&mut wram, COMMANDS, 0xff2d);
    write_word(&mut wram, ACTIVE, 0xff2d);
    write_word(&mut wram, DELAYS, 8);
    assert_eq!(
        restore(&wram, SetUpload::InProgress).set_loading(),
        Some(&MusicSet::CERES)
    );
    assert_eq!(restore(&wram, SetUpload::Idle).set_loading(), None);
    write_word(&mut wram, NEXT, 0);
    let stranded = restore(&wram, SetUpload::Idle);
    assert_eq!(stranded.checkpoint().left_behind.get(), 1);
    assert_eq!(stranded.reply().waiting, MusicWaiting::Pending);
    assert_eq!(
        read_state(&wram, SetUpload::InProgress)
            .ok()
            .map(|saved| saved.active),
        None
    );
}
