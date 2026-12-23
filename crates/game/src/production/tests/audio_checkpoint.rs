use super::{AdmissionFault, Production, fixtures};
use crate::production::audio::Content;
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

fn effect_history(pitch: u8) -> State {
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
    state.sender.request_lines[group] = request;
    state
}

fn admit(state: State, content: Content) -> Production {
    fixtures::admit_audio(state, content).unwrap()
}

#[test]
fn audio_checkpoint_refuses_another_ruleset() {
    let production = admit(fixtures::transport(), fixtures::audio_content());
    let saved = production.save().unwrap();

    assert_eq!(
        Production::restore(
            &saved,
            production.content().clone(),
            crate::production::Rules {
                front_end: Some(crate::production::played::front_end::Rules::REFERENCE),
                ..crate::production::Rules::default()
            }
        ),
        Err(AdmissionFault::RulesChanged)
    );
}

struct PitchValues {
    boundary: u8,
    neighbour: u8,
    invalid: u8,
}

struct PitchByte {
    offset: usize,
    old: u8,
    new: u8,
}

fn check_rejected_pitch(
    [state, alternate]: [State; 2],
    content: Content,
    PitchValues {
        boundary,
        neighbour,
        invalid,
    }: PitchValues,
) {
    let production = admit(state, content.clone());
    let mut saved = production.save().unwrap();
    let alternate_save = admit(alternate, content).save().unwrap();
    let mut bytes = saved.state.into_vec();
    let alternate_bytes = alternate_save.state.as_slice();
    assert_eq!(bytes.len(), alternate_bytes.len());
    let changes: Vec<_> = bytes
        .iter()
        .zip(alternate_bytes)
        .enumerate()
        .filter(|(_, (left, right))| left != right)
        .map(|(offset, (&old, &new))| PitchByte { offset, old, new })
        .collect();
    let [PitchByte { offset, old, new }] = changes.as_slice() else {
        panic!("expected one saved pitch byte to differ");
    };
    assert_eq!((*old, *new), (boundary, neighbour));
    bytes[*offset] = invalid;
    saved.state = canonical::CheckpointBytes::from_raw(bytes);
    assert_eq!(
        production.restore_from(&saved).map(|_| ()),
        Err(AdmissionFault::Checkpoint(canonical::DecodeError::Refused)),
        "restore must refuse pitch {invalid}"
    );
}

#[test]
fn echo_writes_use_the_saved_choice_tags() {
    for (tag, writes) in [(0, EchoWrites::Disabled), (1, EchoWrites::Enabled)] {
        let saved = [tag];
        assert_eq!(canonical::try_to_bytes(&writes).unwrap().as_slice(), saved);
        assert_eq!(canonical::from_raw_bytes::<EchoWrites>(&saved), Ok(writes));
    }
    assert_eq!(
        canonical::from_raw_bytes::<EchoWrites>(&[2]),
        Err(canonical::DecodeError::UnknownVariant {
            type_name: "EchoWrites",
            tag: 2,
        }),
    );
}

#[test]
fn restore_refuses_music_pitch_below_minimum() {
    check_rejected_pitch(
        [music_history(19), music_history(20)],
        fixtures::audio_content(),
        PitchValues {
            boundary: 19,
            neighbour: 20,
            invalid: 18,
        },
    );
}

#[test]
fn restore_refuses_music_pitch_above_maximum() {
    check_rejected_pitch(
        [music_history(51), music_history(50)],
        fixtures::audio_content(),
        PitchValues {
            boundary: 51,
            neighbour: 50,
            invalid: 52,
        },
    );
}

#[test]
fn restore_refuses_effect_pitch_above_maximum() {
    check_rejected_pitch(
        [effect_history(71), effect_history(70)],
        fixtures::audio_content(),
        PitchValues {
            boundary: 71,
            neighbour: 70,
            invalid: 72,
        },
    );
}

#[test]
fn audio_admits_the_appended_cue_with_its_checked_clip() {
    let mut state = fixtures::transport();
    state.sender.senders[SoundGroup::Ambient].progress =
        sound::SenderProgress::AwaitCue(CueId::ShaftExplosion);
    state.sender.request_lines[SoundGroup::Ambient] = Request::Cue(CueId::ShaftExplosion);
    assert!(matches!(
        fixtures::admit_audio(state.clone(), fixtures::audio_content()),
        Err(AdmissionFault::Audio(_)),
    ));

    let mut graph = fixtures::audio_content().graph().clone();
    let clip = graph.effects[&CueId::Land].clone();
    let _ = graph.effects.insert(CueId::ShaftExplosion, clip);
    let mut rows: Vec<sound::EffectBankRow> = graph.effect_bank.into();
    rows.push(sound::EffectBankRow::new(
        CueId::ShaftExplosion,
        SoundGroup::Ambient,
        sound::EffectOccasion::Usual,
        sound::CueAllowance::Six,
    ));
    graph.effect_bank = sound::EffectBank::new(rows).unwrap();
    let content = Content::checked(graph, 1, 2).unwrap();
    let production = admit(state, content);
    let restored = production
        .restore_from(&production.save().unwrap())
        .unwrap();
    assert_eq!(restored, production);
}
