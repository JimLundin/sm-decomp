use super::*;
fn restarts(before: &SongState) -> bool {
    before.tracks[0].note.0.get() == 1
        && before.tracks[0].position == TrackPosition::Root { cursor: 1 }
}
pub fn resident_vector(row: &ResidentRow, mix: &MixFixture) {
    assert!(row.inputs.is_empty(), "no new selection request");
    let (song, tracks) = song(&row.tracks, row.mix.as_ref().unwrap_or(mix));
    let content = content(BTreeMap::new(), tracks);
    let resident = music_reply(&row.resident_identity, row.resident_reply_alias);
    let mut state = fresh_state(song);
    state.resident_music_reply = resident.clone();
    let mut aliases = Vec::new();
    let mut restarted = 0u64;
    for _ in 0..row.music_turns {
        if restarts(&state.song) {
            restarted = restarted.saturating_add(1);
        }
        play(&mut state, &content, &[], ONE_MUSIC_TURN);
        assert_eq!(state.music_reply, resident);
        assert_eq!(state.resident_music_reply, resident);
        aliases.push(state.music_reply.original_byte);
    }
    assert_eq!(aliases, row.expected_reply_aliases, "{}", row.id);
    assert_eq!(restarted, row.after_restarts, "{}", row.id);
}
#[test]
fn every_original_byte_is_published_as_supplied() {
    let root = vectors();
    let row = &root.resident_reply[0];
    let (song, tracks) = song(&row.tracks, row.mix.as_ref().unwrap_or(&root.fixture_mix));
    let content = content(BTreeMap::new(), tracks);
    for original_byte in 0..=u8::MAX {
        let resident = music_reply("independent caller identity", original_byte);
        let mut state = fresh_state(song.clone());
        state.resident_music_reply = resident.clone();
        play(&mut state, &content, &[], ONE_MUSIC_TURN);
        assert_eq!(state.music_reply, resident);
        assert_eq!(state.resident_music_reply, resident);
        let mut quiet = roundtrip(&state);
        play(&mut quiet, &content, &[], NO_TURN);
        assert_eq!(
            quiet, state,
            "a frame without music turns publishes nothing"
        );
    }
}
