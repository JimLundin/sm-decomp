use super::{AdmissionFault, Production, fixtures};
use crate::production::audio::Content;
use sound::{
    CueId, EchoWrites, EffectPitch, MusicalPitch, OfferCurrent, Request, SenderCheckpoint,
    SoundGroup, State,
};

fn music_history(pitch: u8) -> State {
    let base = fixtures::transport();
    let mut tracks = base.song.tracks;
    let first = tracks.first_mut().expect("a music track");
    *first = sound::TrackState {
        pitch: MusicalPitch::new(pitch).unwrap(),
        ..first.clone()
    };
    State {
        song: sound::SongState {
            tracks,
            ..base.song
        },
        ..base
    }
}

fn effect_history(pitch: u8) -> State {
    let cue = CueId::Beam;
    let request = Request::Cue(cue);
    let fresh = SenderCheckpoint::new(OfferCurrent::ENABLED);
    let mut request_lines = fresh.request_lines;
    request_lines[SoundGroup::Action] = request;
    let sender = SenderCheckpoint {
        request_lines,
        ..fresh
    };
    fixtures::transport_with_action(sender, Some(EffectPitch::new(pitch).unwrap()))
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

fn changed_bytes(saved: &[u8], alternate: &[u8]) -> Vec<PitchByte> {
    saved
        .iter()
        .enumerate()
        .map(|(offset, &old)| PitchByte {
            offset,
            old,
            new: *alternate.get(offset).expect("an alternate saved byte"),
        })
        .filter(|change| change.old != change.new)
        .collect()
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
    let saved = production.save().unwrap();
    let alternate_save = admit(alternate, content).save().unwrap();
    let mut bytes = saved.state.into_vec();
    let alternate_bytes = alternate_save.state.as_slice();
    assert_eq!(bytes.len(), alternate_bytes.len());
    let changes = changed_bytes(&bytes, alternate_bytes);
    let &[PitchByte { offset, old, new }] = changes
        .as_array::<1>()
        .expect("expected one saved pitch byte to differ");
    assert_eq!((old, new), (boundary, neighbour));
    bytes
        .get_mut(offset..=offset)
        .expect("the saved pitch byte")
        .fill(invalid);
    let refused = crate::production::SavedProduction {
        state: canonical::CheckpointBytes::from_raw(bytes),
        ..saved
    };
    assert_eq!(
        production.restore_from(&refused).map(|_| ()),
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
    let state = awaiting_explosion_cue();
    assert_eq!(
        fixtures::admit_audio(state.clone(), fixtures::audio_content()).err(),
        Some(AdmissionFault::Audio(
            crate::production::audio::Fault::Refused(sound::Inadmissible::SenderGroup)
        )),
    );
    let production = admit(state, appended_explosion_content());
    let restored = production
        .restore_from(&production.save().unwrap())
        .unwrap();
    assert_eq!(restored, production);
}

fn awaiting_explosion_cue() -> State {
    let base = fixtures::transport();
    let mut senders = base.sender.senders;
    senders[SoundGroup::Ambient] = sound::SenderState {
        progress: sound::SenderProgress::AwaitCue(CueId::ShaftExplosion),
        ..senders[SoundGroup::Ambient].clone()
    };
    let mut request_lines = base.sender.request_lines;
    request_lines[SoundGroup::Ambient] = Request::Cue(CueId::ShaftExplosion);
    State {
        sender: SenderCheckpoint {
            senders,
            request_lines,
            ..base.sender
        },
        ..base
    }
}

fn appended_explosion_content() -> Content {
    let mut graph = fixtures::audio_content().graph().clone();
    let clip = graph.effects.get(&CueId::Land).cloned().expect("land");
    let _ = graph.effects.insert(CueId::ShaftExplosion, clip);
    let explosion = sound::EffectBankRow::new(
        CueId::ShaftExplosion,
        SoundGroup::Ambient,
        sound::EffectOccasion::Usual,
        sound::CueAllowance::Six,
    );
    let rows = Vec::<sound::EffectBankRow>::from(graph.effect_bank)
        .into_iter()
        .chain(core::iter::once(explosion))
        .collect::<Vec<sound::EffectBankRow>>();
    let revised_graph = sound::Content {
        effect_bank: sound::EffectBank::new(&rows).unwrap(),
        ..graph
    };
    Content::checked(revised_graph, 1, 2).unwrap()
}
