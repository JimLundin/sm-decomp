use super::{
    AdmissionFault, Production, ProductionContent, ProductionRules, ProductionSeed, fixtures,
};
use sound::{
    CueId, EchoWrites, EffectPitch, EffectVoiceId, LivePart, MusicalPitch, PartState, Playback,
    ReleaseMemory, Request, SoundGroup, State,
};
use std::num::NonZeroU8;

fn music_history(pitch: u8) -> State {
    let mut state = fixtures::transport();
    state.song.tracks[0].pitch = MusicalPitch::new(pitch).unwrap();
    state
}

fn effect_history(pitch: u8) -> (State, ProductionContent) {
    let mut state = fixtures::transport();
    let group = SoundGroup::Action;
    let cue = CueId::Beam;
    let request = Request::Cue(cue);
    let saved = &mut state.groups[group];
    saved.history[0] = ReleaseMemory::Active(NonZeroU8::MIN);
    saved.handled = request;
    saved.staged = request;
    saved.reply = request;
    saved.playback = Playback::Active {
        cue,
        parts: vec![PartState::Live(LivePart {
            voice: EffectVoiceId::V7,
            cursor: 1,
            instruction: 1,
            pitch: EffectPitch::new(pitch).unwrap(),
            fraction: 0,
            motion: None,
        })],
    };
    state.request_lines[group] = request;
    let content = fixtures::audio_content();
    (state, ProductionContent::Audio(Box::new(content)))
}

fn music_content() -> ProductionContent {
    ProductionContent::Audio(Box::new(fixtures::audio_content()))
}

fn admit(state: State, content: ProductionContent) -> Production {
    Production::admit(
        ProductionSeed::Audio(Box::new(state)),
        content,
        ProductionRules::Audio,
    )
    .unwrap()
}

#[test]
fn audio_checkpoint_refuses_playback_rules() {
    let content = music_content();
    let saved = admit(fixtures::transport(), content.clone())
        .save()
        .unwrap();

    assert_eq!(
        Production::restore(&saved, content, ProductionRules::Playback),
        Err(AdmissionFault::RulesChanged)
    );
}

fn check_rejected_pitch(
    [state, alternate]: [State; 2],
    content: ProductionContent,
    [boundary, neighbour, invalid]: [u8; 3],
) {
    let mut saved = admit(state, content.clone()).save().unwrap();
    let alternate = admit(alternate, content.clone()).save().unwrap();
    assert_eq!(saved.state.len(), alternate.state.len());
    let changes: Vec<_> = saved
        .state
        .iter()
        .zip(&alternate.state)
        .enumerate()
        .filter(|(_, (left, right))| left != right)
        .map(|(index, (&left, &right))| (index, left, right))
        .collect();
    let [(offset, old, new)] = changes.as_slice() else {
        panic!("expected one saved pitch byte to differ");
    };
    assert_eq!((*old, *new), (boundary, neighbour));
    saved.state[*offset] = invalid;
    assert_eq!(
        Production::restore(&saved, content, ProductionRules::Audio).map(|_| ()),
        Err(AdmissionFault::Checkpoint(canonical::DecodeError::Refused)),
        "restore must refuse pitch {invalid}"
    );
}

#[test]
fn echo_writes_use_the_saved_boolean_encoding() {
    for (enabled, writes) in [(false, EchoWrites::Disabled), (true, EchoWrites::Enabled)] {
        let saved = canonical::to_bytes(&enabled);
        assert_eq!(canonical::to_bytes(&writes), saved);
        assert_eq!(canonical::from_bytes::<EchoWrites>(&saved), Ok(writes));
    }
    assert_eq!(
        canonical::from_bytes::<EchoWrites>(&[2]),
        Err(canonical::DecodeError::InvalidBool(2)),
    );
}

#[test]
fn restore_refuses_music_pitch_below_minimum() {
    check_rejected_pitch(
        [music_history(19), music_history(20)],
        music_content(),
        [19, 20, 18],
    );
}

#[test]
fn restore_refuses_music_pitch_above_maximum() {
    check_rejected_pitch(
        [music_history(51), music_history(50)],
        music_content(),
        [51, 50, 52],
    );
}

#[test]
fn restore_refuses_effect_pitch_above_maximum() {
    let (state, content) = effect_history(71);
    let (alternate, _) = effect_history(70);
    check_rejected_pitch([state, alternate], content, [71, 70, 72]);
}

#[test]
fn audio_admits_the_appended_cue_with_its_checked_clip() {
    let mut state = fixtures::transport();
    state.senders[SoundGroup::Ambient].progress =
        sound::SenderProgress::AwaitCue(CueId::ShaftExplosion);
    state.request_lines[SoundGroup::Ambient] = Request::Cue(CueId::ShaftExplosion);
    assert!(matches!(
        Production::admit(
            ProductionSeed::Audio(Box::new(state.clone())),
            music_content(),
            ProductionRules::Audio,
        ),
        Err(AdmissionFault::Audio(_)),
    ));

    let mut graph = fixtures::audio_content().graph().clone();
    let clip = graph.effects[&CueId::Land].clone();
    graph.effects.insert(CueId::ShaftExplosion, clip);
    let content = ProductionContent::Audio(Box::new(
        crate::production::audio::Content::checked(graph, 1, 2).unwrap(),
    ));
    let production = admit(state, content.clone());
    let restored =
        Production::restore(&production.save().unwrap(), content, ProductionRules::Audio).unwrap();
    assert_eq!(restored, production);
}
