use super::{
    LAST_SHARED, LAST_TRACK, LOCAL, LocalTrack, MusicHeard, MusicPlace, MusicSet,
    MusicTrackSelection, SETS, SetNumber, bank, named_track_number, room_music, set_at, set_number,
    track_at, track_number,
};

fn read_back(id: u16) -> Option<u16> {
    let MusicHeard::Track(track) = track_at(id)? else {
        return None;
    };
    track_number(&track)
}

#[test]
fn native_music_round_trips_without_labels_for_local_places() {
    let bank = bank().unwrap();
    for SetNumber { set, number } in SETS {
        assert_eq!(set_at(number).as_ref(), Some(&set));
        assert_eq!(set_number(&set), Some(number));
    }
    for LocalTrack {
        set,
        track: name,
        place,
    } in LOCAL
    {
        let track = bank.resolve_track(&name).unwrap();
        assert_eq!(named_track_number(&name), track_number(&track));
        assert_eq!(track_number(&track), Some(place + LAST_SHARED));
        assert_eq!(bank.track_label(Some(&set), &track), Some(&name));
    }
    for id in 1..=LAST_TRACK {
        assert_eq!(read_back(id), Some(id));
    }
    assert_eq!(track_at(0x80), None);
    assert_eq!(
        track_number(&MusicTrackSelection::Place(MusicPlace::new(124).unwrap())),
        None
    );
    assert_eq!(
        track_number(&MusicTrackSelection::Place(
            MusicPlace::new(u16::MAX).unwrap()
        )),
        None
    );
    assert_eq!(room_music(0x2e, 0), None);
    assert_eq!(room_music(0, 0x81), None);
}

#[test]
fn a_room_can_name_silence_or_inherit_each_music_field() {
    let silent = room_music(0, 0x80).unwrap();
    assert_eq!(silent.set, None);
    assert_eq!(silent.track, Some(MusicHeard::Silence));
    let inherited = room_music(0x2d, 0).unwrap();
    assert_eq!(inherited.set, Some(MusicSet::CERES));
    assert_eq!(inherited.track, None);
    let local = room_music(0x2d, 5).unwrap();
    assert_eq!(local.track, track_at(5));
}
