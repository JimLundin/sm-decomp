use super::{
    BTreeSet, EffectFixture, EffectVoiceId, MusicEvent, ONE_EFFECT_TURN, ONE_MUSIC_TURN,
    SongFixture, SongMix, SongState, State, TrackContent, VoiceId, after_turn, content,
    effect_fixture, effect_state, song, vectors,
};
use std::iter::once;

const IDENTITIES: [VoiceId; 8] = [
    VoiceId::FirstMusic,
    VoiceId::SecondMusic,
    VoiceId::Effect(EffectVoiceId::V2),
    VoiceId::Effect(EffectVoiceId::V3),
    VoiceId::Effect(EffectVoiceId::V4),
    VoiceId::Effect(EffectVoiceId::V5),
    VoiceId::Effect(EffectVoiceId::V6),
    VoiceId::Effect(EffectVoiceId::V7),
];

#[test]
fn every_echo_subset_leaves_effect_ownership_alone() {
    let root = vectors();
    let mix = &root.fixture_mix;
    let control = root
        .control
        .iter()
        .find(|r| r.id == "M-echo-all-voices")
        .expect("echo choice vector");
    let SongFixture {
        state: song,
        graphs: tracks,
    } = song(&control.tracks, control.mix.as_ref().unwrap_or(mix));
    let effect = root
        .effect
        .iter()
        .find(|r| r.id == "E-contact-occupied")
        .expect("occupied effect vector");
    let subsets = EchoSubsets {
        song,
        tracks,
        fixture: effect_fixture(effect),
        reservations: BTreeSet::from([EffectVoiceId::V2, EffectVoiceId::V5]),
        mix: mix.clone(),
    };
    for mask in 0u16..256 {
        let selected = BTreeSet::from_iter(
            IDENTITIES
                .iter()
                .enumerate()
                .filter(|(i, _)| mask & (1 << i) != 0)
                .map(|(_, &v)| v),
        );
        subsets.check(&selected);
    }
}

struct EchoSubsets {
    song: SongState,
    tracks: Vec<TrackContent>,
    fixture: EffectFixture,
    reservations: BTreeSet<EffectVoiceId>,
    mix: SongMix,
}

impl EchoSubsets {
    fn check(&self, selected: &BTreeSet<VoiceId>) {
        let fixture = &self.fixture;
        let mut state = State {
            song: SongState {
                mix: SongMix {
                    echo_voices: selected.clone(),
                    ..self.song.mix.clone()
                },
                ..self.song.clone()
            },
            reservations: self.reservations.clone(),
            ..effect_state(fixture, &self.mix)
        };
        let retained_song = state.song.clone();
        let effect_content = content(fixture.content.effects.clone(), self.tracks.clone());
        state = after_turn(&state, &effect_content, &[], ONE_EFFECT_TURN);
        assert_eq!(state.song.tracks, retained_song.tracks);
        let owned = BTreeSet::from([EffectVoiceId::V7]);
        assert_eq!(state.groups[fixture.group].playback.owned_voices(), owned);
        let remaining = BTreeSet::from_iter(
            selected
                .iter()
                .copied()
                .filter(|&voice| voice != VoiceId::Effect(EffectVoiceId::V7)),
        );
        assert_eq!(state.song.mix.echo_voices, remaining);
        let chosen = with_echo_choice(&self.tracks, selected);
        let music = content(fixture.content.effects.clone(), chosen);
        state = after_turn(&state, &music, &[], ONE_MUSIC_TURN);
        assert_eq!(&state.song.mix.echo_voices, selected);
        assert_eq!(state.reservations, self.reservations);
        assert_eq!(state.groups[fixture.group].playback.owned_voices(), owned);
    }
}

fn with_echo_choice(tracks: &[TrackContent], selected: &BTreeSet<VoiceId>) -> Vec<TrackContent> {
    let missing = "first event of the first echo track";
    let track = tracks.first().expect(missing);
    let phrase = track.phrases.first().expect(missing);
    let event = phrase.first().expect(missing);
    let chosen = Vec::from_iter(
        once(echo_choice(event, selected).expect("an echo choice"))
            .chain(phrase.iter().skip(1).cloned()),
    );
    let first = TrackContent {
        phrases: Vec::from_iter(once(chosen).chain(track.phrases.iter().skip(1).cloned())),
    };
    Vec::from_iter(once(first).chain(tracks.iter().skip(1).cloned()))
}

fn echo_choice(event: &MusicEvent, selected: &BTreeSet<VoiceId>) -> Option<MusicEvent> {
    match event {
        &MusicEvent::EchoMix { left, right, .. } => Some(MusicEvent::EchoMix {
            voices: selected.clone(),
            left,
            right,
        }),
        MusicEvent::Timing { .. }
        | MusicEvent::Tone(_)
        | MusicEvent::Sustain
        | MusicEvent::Loudness(_)
        | MusicEvent::Ramp { .. }
        | MusicEvent::MasterLoudness(_)
        | MusicEvent::Timbre(_)
        | MusicEvent::Offset(_)
        | MusicEvent::Percussion(_)
        | MusicEvent::EchoSpace { .. }
        | MusicEvent::Repeat { .. }
        | MusicEvent::Complete => None,
    }
}
