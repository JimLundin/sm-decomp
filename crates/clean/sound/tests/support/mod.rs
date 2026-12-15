mod frames;
mod identity;
pub mod records;
mod resident;
mod retention;
use super::*;
pub use frames::frame_vector;
pub use resident::resident_vector;
pub use retention::{echo_vector, history_vector};
struct EffectFixture {
    group: SoundGroup,
    cue: CueId,
    audio: GroupState,
    content: Content,
    occupied: BTreeSet<EffectVoiceId>,
}
const fn fixture_part(cursor: usize, instruction: u8, voice: EffectVoiceId) -> PartState {
    PartState::Live(LivePart {
        voice,
        cursor,
        instruction,
        pitch: ep(0),
        fraction: 0,
        motion: None,
    })
}
fn effect_fixture(row: &EffectRow) -> EffectFixture {
    let group = row.group;
    let motion = row.slide_speed.map(|speed| PitchMotion {
        speed: nz(speed),
        target: ep(row.slide_target.expect("slide target")),
    });
    let cue = match (&motion, group) {
        (Some(_), _) => CueId::Door,
        (None, SoundGroup::Action) => CueId::Spin,
        (None, SoundGroup::Ambient) => CueId::BackgroundSilence,
        (None, SoundGroup::Contact) => CueId::Footstep,
    };
    let part = EffectPartContent {
        spans: Vec::from_iter(std::iter::repeat_n(
            EffectSpan {
                duration: EffectTurns(nz(row.duration)),
                pitch: ep(row.pitch),
                timbre: TimbreId(0),
                motion: motion.clone(),
            },
            row.intro_parts.saturating_add(row.loop_parts).max(1),
        )),
        loop_start: if row.loop_parts > 0 {
            Some(row.intro_parts)
        } else {
            None
        },
    };
    let parts = if motion.is_some() || row.first_finished == FirstPart::Finished {
        2
    } else {
        1
    };
    let mut history = release_fixture(
        &row.release,
        if group == SoundGroup::Contact { 2 } else { 1 },
    );
    let playback = match row.prepared_remaining {
        Some(remaining) => Playback::Active {
            cue,
            parts: Vec::from([
                fixture_part(0, remaining, EffectVoiceId::V7),
                fixture_part(0, remaining, EffectVoiceId::V6),
            ]),
        },
        None if row.first_finished == FirstPart::Finished => {
            history[1] = ReleaseMemory::Active(nz(1));
            Playback::Active {
                cue,
                parts: Vec::from([PartState::Finished, fixture_part(0, 1, EffectVoiceId::V6)]),
            }
        }
        None => Playback::Prepared { cue },
    };
    EffectFixture {
        group,
        cue,
        audio: GroupState {
            history,
            handled: Request::Cue(cue),
            staged: Request::Cue(cue),
            reply: Request::Absent,
            playback,
        },
        content: content(
            BTreeMap::from([(
                cue,
                EffectClip {
                    parts: Vec::from_iter(std::iter::repeat_n(part, parts)),
                },
            )]),
            Vec::new(),
        ),
        occupied: effect_voices(&row.occupied),
    }
}
const fn release_memory(count: u8) -> ReleaseMemory {
    match NonZeroU8::new(count) {
        Some(count) => ReleaseMemory::Active(count),
        None => ReleaseMemory::Inactive,
    }
}
fn release_fixture(declared: &[u8], count: usize) -> ReleaseHistory {
    declared
        .iter()
        .copied()
        .map(release_memory)
        .chain(std::iter::repeat(ReleaseMemory::Inactive))
        .take(count)
        .collect()
}
fn effect_state(fixture: &EffectFixture, mix: &MixFixture) -> State {
    let mut state = fresh_state(silent_song(mix));
    state.groups[fixture.group] = fixture.audio.clone();
    state.request_lines[fixture.group] = Request::Cue(fixture.cue);
    state.reservations.clone_from(&fixture.occupied);
    state
}
fn live_parts(playback: &Playback) -> Vec<(usize, &LivePart)> {
    let Playback::Active { parts, .. } = playback else {
        return Vec::new();
    };
    parts
        .iter()
        .enumerate()
        .filter_map(|(identity, part)| match part {
            PartState::Live(live) => Some((identity, live)),
            PartState::Finished => None,
        })
        .collect()
}
pub fn effect_vector(row: &EffectRow, mix: &MixFixture) {
    let fixture = effect_fixture(row);
    let mut state = effect_state(&fixture, mix);
    for _ in 0..row.turns {
        play(&mut state, &fixture.content, &[], ONE_EFFECT_TURN);
    }
    let audio = &state.groups[fixture.group];
    assert!(
        matches!(audio.playback, Playback::Active { .. }),
        "allocation has completed"
    );
    let id = &row.id;
    for (identity, live) in live_parts(&audio.playback) {
        agree(id, "after_pitch", row.after_pitch, live.pitch.get());
        agree(id, "after_fraction", row.after_fraction, live.fraction);
        agree(
            id,
            "after_instruction",
            row.after_instruction,
            live.instruction,
        );
        agree(
            id,
            "after_release",
            row.after_release,
            audio.history[identity].remaining(),
        );
        agree(
            id,
            "after_span",
            row.after_span,
            live.cursor.saturating_sub(1),
        );
    }
    if let Some(expected) = &row.after_voices {
        let voices: Vec<_> = live_parts(&audio.playback)
            .into_iter()
            .map(|(_, live)| live.voice)
            .collect();
        let expected: Vec<_> = expected.iter().copied().map(effect_voice).collect();
        assert_eq!(voices, expected, "{id}");
    }
    agree(
        id,
        "after_owned",
        row.after_owned,
        audio.playback.owned_voices().len(),
    );
}
#[test]
fn shaft_explosion_plays_one_finite_ambient_part() {
    let mut state = fresh_state(silent_song(&vectors().fixture_mix));
    let cue = CueId::ShaftExplosion;
    let clip = EffectClip {
        parts: Vec::from([EffectPartContent {
            spans: Vec::from([EffectSpan {
                duration: EffectTurns(nz(1)),
                pitch: ep(24),
                timbre: TimbreId(0),
                motion: None,
            }]),
            loop_start: None,
        }]),
    };
    let content = content(BTreeMap::from([(cue, clip)]), Vec::new());
    let offer = Offer {
        cue,
        allowance: QueueAllowance::Six,
        permission: OfferPermission::Enabled,
    };
    let group = SoundGroup::Ambient;
    play(&mut state, &content, &[offer], ONE_EFFECT_TURN);
    play(&mut state, &content, &[], ONE_EFFECT_TURN);
    assert_eq!(state.groups[group].reply, Request::Cue(cue));
    assert_eq!(state.groups[group].playback, Playback::Prepared { cue });

    play(&mut state, &content, &[], ONE_EFFECT_TURN);
    assert_eq!(
        state.groups[group].playback.owned_voices(),
        BTreeSet::from([EffectVoiceId::V7])
    );
    for _ in 0..3 {
        play(&mut state, &content, &[], ONE_EFFECT_TURN);
    }
    assert_eq!(
        state.groups[group].playback,
        Playback::Active {
            cue,
            parts: vec![PartState::Finished],
        }
    );
}
pub fn staged_vector(row: &StagedRow, mix: &MixFixture) {
    let group = SoundGroup::Contact;
    let playing = if row.protected == StagedProtection::Protected {
        CueId::Door
    } else {
        CueId::Footstep
    };
    let clip = EffectClip {
        parts: Vec::from([EffectPartContent {
            spans: Vec::from([EffectSpan {
                duration: EffectTurns(nz(10)),
                pitch: ep(24),
                timbre: TimbreId(0),
                motion: None,
            }]),
            loop_start: None,
        }]),
    };
    let content = content(
        BTreeMap::from([(CueId::Footstep, clip.clone()), (CueId::Door, clip)]),
        Vec::new(),
    );
    let staged = request_named(&row.staged);
    let mut state = fresh_state(silent_song(mix));
    state.groups[group] = GroupState {
        history: Vec::from_iter(std::iter::repeat_n(ReleaseMemory::Inactive, 2)),
        handled: request_named(&row.handled),
        staged,
        reply: Request::Absent,
        playback: Playback::Active {
            cue: playing,
            parts: Vec::from([PartState::Live(LivePart {
                voice: EffectVoiceId::V7,
                cursor: 1,
                instruction: 10,
                pitch: ep(24),
                fraction: 0,
                motion: None,
            })]),
        },
    };
    state.request_lines[group] = staged;
    play(&mut state, &content, &[], ONE_EFFECT_TURN);
    let audio = &state.groups[group];
    let id = &row.id;
    assert_eq!(audio.handled, request_named(&row.after_handled), "{id}");
    assert_eq!(audio.reply, request_named(&row.after_reply), "{id}");
    assert_eq!(audio.staged, state.request_lines[group], "{id}");
    let decision = if matches!(audio.playback, Playback::Prepared { .. }) {
        Decision::Prepare
    } else {
        Decision::Continue
    };
    assert_eq!(row.decision, decision, "{id}");
}
