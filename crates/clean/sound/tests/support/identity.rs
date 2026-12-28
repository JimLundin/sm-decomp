use super::{
    BTreeSet, EffectVoiceId, MusicEvent, ONE_EFFECT_TURN, ONE_MUSIC_TURN, SongFixture, State,
    VoiceId, content, effect_fixture, effect_state, play, song, vectors,
};
#[test]
fn every_echo_subset_leaves_effect_ownership_alone() {
    let root = vectors();
    let mix = &root.fixture_mix;
    let identities = [
        VoiceId::FirstMusic,
        VoiceId::SecondMusic,
        VoiceId::Effect(EffectVoiceId::V2),
        VoiceId::Effect(EffectVoiceId::V3),
        VoiceId::Effect(EffectVoiceId::V4),
        VoiceId::Effect(EffectVoiceId::V5),
        VoiceId::Effect(EffectVoiceId::V6),
        VoiceId::Effect(EffectVoiceId::V7),
    ];
    let control = root
        .control
        .iter()
        .find(|r| r.id == "M-echo-all-voices")
        .expect("echo choice vector");
    let SongFixture {
        state: song,
        graphs: mut tracks,
    } = song(&control.tracks, control.mix.as_ref().unwrap_or(mix));
    let effect = root
        .effect
        .iter()
        .find(|r| r.id == "E-contact-occupied")
        .expect("occupied effect vector");
    let fixture = effect_fixture(effect);
    let reservations = BTreeSet::from([EffectVoiceId::V2, EffectVoiceId::V5]);
    for mask in 0u16..256 {
        let selected = BTreeSet::from_iter(
            identities
                .iter()
                .enumerate()
                .filter(|(i, _)| mask & (1 << i) != 0)
                .map(|(_, &v)| v),
        );
        let mut state = State {
            song: song.clone(),
            ..effect_state(&fixture, mix)
        };
        state.song.mix.echo_voices.clone_from(&selected);
        state.reservations.clone_from(&reservations);
        let retained_song = state.song.clone();
        let effect_content = content(fixture.content.effects.clone(), tracks.clone());
        play(&mut state, &effect_content, &[], ONE_EFFECT_TURN);
        assert_eq!(state.song.tracks, retained_song.tracks);
        let owned = BTreeSet::from([EffectVoiceId::V7]);
        assert_eq!(state.groups[fixture.group].playback.owned_voices(), owned);
        let mut remaining = selected.clone();
        let _ = remaining.remove(&VoiceId::Effect(EffectVoiceId::V7));
        assert_eq!(state.song.mix.echo_voices, remaining);
        let choice = tracks
            .first_mut()
            .and_then(|track| track.phrases.first_mut())
            .and_then(|phrase| phrase.first_mut())
            .expect("first event of the first echo track");
        let MusicEvent::EchoMix { voices, .. } = choice else {
            panic!("an echo choice");
        };
        voices.clone_from(&selected);
        let music = content(fixture.content.effects.clone(), tracks.clone());
        play(&mut state, &music, &[], ONE_MUSIC_TURN);
        assert_eq!(state.song.mix.echo_voices, selected);
        assert_eq!(state.reservations, reservations);
        assert_eq!(state.groups[fixture.group].playback.owned_voices(), owned);
    }
}
