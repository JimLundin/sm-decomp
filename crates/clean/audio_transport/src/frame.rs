use crate::sender::{self, Offered};
use crate::{effects, music};
use std::collections::BTreeSet;
use types::audio::{Content, EffectVoiceId, SoundGroup, State};
const MOST_TURNS: u8 = 2;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TurnCount(u8);
impl TurnCount {
    pub const ZERO: Self = Self(0);
    pub const ONE: Self = Self(1);
    pub const TWO: Self = Self(MOST_TURNS);
    #[must_use]
    pub const fn new(turns: u8) -> Option<Self> {
        if turns <= MOST_TURNS {
            Some(Self(turns))
        } else {
            None
        }
    }
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectCadence {
    AroundService { before: TurnCount, after: TurnCount },
    WithoutService(TurnCount),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameCadence {
    pub effects: EffectCadence,
    pub music: TurnCount,
}
pub fn play(state: &mut State, content: &Content, offers: &[Offered], cadence: FrameCadence) {
    for &offered in offers {
        if let Some(row) = content.cues.get(&offered.offer.cue) {
            sender::offer(&mut state.senders[row.group].queue, offered);
        }
    }
    match cadence.effects {
        EffectCadence::AroundService { before, after } => {
            effect_turns(state, content, before);
            serve(state);
            effect_turns(state, content, after);
        }
        EffectCadence::WithoutService(turns) => effect_turns(state, content, turns),
    }
    for _ in 0..cadence.music.get() {
        music_turn(state, content);
    }
}
fn effect_turns(state: &mut State, content: &Content, turns: TurnCount) {
    for _ in 0..turns.get() {
        effect_turn(state, content);
    }
}
fn effect_turn(state: &mut State, content: &Content) {
    for group in SoundGroup::IN_TURN_ORDER {
        let occupied = occupied_beyond(state, group);
        let audio = &mut state.groups[group];
        effects::turn(
            audio,
            &content.cues,
            &occupied,
            &mut state.song.mix.echo_voices,
        );
        audio.reply = audio.handled;
        audio.staged = state.request_lines[group];
    }
}
fn occupied_beyond(state: &State, group: SoundGroup) -> BTreeSet<EffectVoiceId> {
    let others = state
        .groups
        .iter()
        .filter(|(other, _)| *other != group)
        .flat_map(|(_, audio)| audio.playback.owned_voices());
    state.reservations.iter().copied().chain(others).collect()
}
fn serve(state: &mut State) {
    for group in SoundGroup::IN_TURN_ORDER {
        sender::serve(
            &mut state.senders[group],
            &mut state.request_lines[group],
            state.groups[group].reply,
        );
    }
}
fn music_turn(state: &mut State, content: &Content) {
    music::turn(&mut state.song, &content.tracks);
    state.music_reply.clone_from(&state.resident_music_reply);
}
