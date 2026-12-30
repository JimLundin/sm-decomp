use super::records::ResidentTurn;
use super::{
    BTreeMap, Content, NO_TURN, ONE_MUSIC_TURN, ResidentMusicReply, ResidentRow, SongFixture,
    SongMix, SongState, TrackPosition, after_turn, content, fresh_state, music_reply, roundtrip,
    song, vectors,
};
fn is_restart_cut(before: &SongState) -> bool {
    let first = before.tracks.first().expect("first resident track");
    first.note.turns() == 1 && first.position == TrackPosition::Root { cursor: 1 }
}
pub(crate) fn resident_vector(row: &ResidentRow, mix: &SongMix) {
    let SongFixture {
        state: song,
        graphs: tracks,
    } = song(&row.tracks, row.mix.as_ref().unwrap_or(mix));
    let content = content(BTreeMap::new(), tracks);
    let resident = music_reply(&row.resident_identity, row.resident_reply_alias);
    let fresh = fresh_state(song);
    let mut run = ResidentRun {
        state: sound::State {
            resident_music_reply: resident.clone(),
            ..fresh
        },
        restarted: 0,
        content,
        resident,
        id: row.id.clone(),
    };
    for (cut, turn) in row.turns.iter().enumerate() {
        run.turn(cut, turn);
    }
    assert_eq!(run.restarted, row.after_restarts, "{}", row.id);
}
struct ResidentRun {
    state: sound::State,
    restarted: u64,
    content: Content,
    resident: ResidentMusicReply,
    id: String,
}
impl ResidentRun {
    fn turn(&mut self, cut: usize, turn: &ResidentTurn) {
        if is_restart_cut(&self.state.song) {
            self.restarted = self.restarted.saturating_add(1);
        }
        self.state = after_turn(&self.state, &self.content, &[], ONE_MUSIC_TURN);
        assert_eq!(self.state.music_reply, self.resident);
        assert_eq!(self.state.resident_music_reply, self.resident);
        assert_eq!(
            self.state.music_reply.original_byte, turn.expect_reply,
            "{} turn {cut}: published music reply",
            self.id
        );
    }
}
#[test]
fn every_original_byte_is_published_as_supplied() {
    let root = vectors();
    let row = root.resident_reply.first();
    let SongFixture {
        state: song,
        graphs: tracks,
    } = song(
        &row.tracks,
        match &row.mix {
            Some(mix) => mix,
            None => &root.fixture_mix,
        },
    );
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
        state = after_turn(&state, &content, &[], ONE_MUSIC_TURN);
        assert_eq!(state.music_reply, resident);
        assert_eq!(state.resident_music_reply, resident);
        let mut quiet = roundtrip(&state);
        quiet = after_turn(&quiet, &content, &[], NO_TURN);
        assert_eq!(
            quiet, state,
            "a frame without music turns publishes nothing"
        );
    }
}
