use super::{
    BTreeMap, NO_TURN, ONE_MUSIC_TURN, ResidentRow, SongFixture, SongMix, SongState, TrackPosition,
    content, fresh_state, music_reply, play, roundtrip, song, vectors,
};
fn is_restart_cut(before: &SongState) -> bool {
    let first = before.tracks.first().expect("first resident track");
    first.note.0.get() == 1 && first.position == TrackPosition::Root { cursor: 1 }
}
pub(crate) fn resident_vector(row: &ResidentRow, mix: &SongMix) {
    let SongFixture {
        state: song,
        graphs: tracks,
    } = song(&row.tracks, row.mix.as_ref().unwrap_or(mix));
    let content = content(BTreeMap::new(), tracks);
    let resident = music_reply(&row.resident_identity, row.resident_reply_alias);
    let mut state = {
        let fresh = fresh_state(song);
        sound::State {
            resident_music_reply: resident.clone(),
            ..fresh
        }
    };
    let mut restarted = 0u64;
    for (cut, turn) in row.turns.iter().enumerate() {
        if is_restart_cut(&state.song) {
            restarted = restarted.saturating_add(1);
        }
        play(&mut state, &content, &[], ONE_MUSIC_TURN);
        assert_eq!(state.music_reply, resident);
        assert_eq!(state.resident_music_reply, resident);
        assert_eq!(
            state.music_reply.original_byte, turn.expect_reply,
            "{} turn {cut}: published music reply",
            row.id
        );
    }
    assert_eq!(restarted, row.after_restarts, "{}", row.id);
}
#[test]
fn every_original_byte_is_published_as_supplied() {
    let root = vectors();
    let row = root.resident_reply.first();
    let SongFixture {
        state: song,
        graphs: tracks,
    } = song(&row.tracks, row.mix.as_ref().unwrap_or(&root.fixture_mix));
    let content = content(BTreeMap::new(), tracks);
    for original_byte in 0..=u8::MAX {
        let resident = music_reply("independent caller identity", original_byte);
        let mut state = {
            let fresh = fresh_state(song.clone());
            sound::State {
                resident_music_reply: resident.clone(),
                ..fresh
            }
        };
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
