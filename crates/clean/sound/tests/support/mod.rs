mod frames;
mod identity;
pub(crate) mod records;
mod resident;
mod retention;
use super::{
    BTreeMap, BTreeSet, Content, CueAllowance, CueId, CueQueue, Decision, DemoPlayback,
    Deserialize, EchoRow, EchoWrites, EffectBank, EffectBankRow, EffectClip, EffectOccasion,
    EffectOffer, EffectPartContent, EffectPitch, EffectRow, EffectSpan, EffectTurns, EffectVoiceId,
    EffectWork, ExplosionSuppression, FirstPart, FrameCadence, FrameCut, FrameRow, GroupState,
    HistoryAction, HistoryRow, LivePart, MusicEvent, MusicTurns, NO_TURN, NonZeroU8,
    ONE_EFFECT_TURN, ONE_MUSIC_TURN, PartState, PitchMotion, Playback, ReleaseHistory,
    ReleaseMemory, Request, ResidentMusicReply, ResidentRow, SERVICE_ONLY, SenderCheckpoint,
    SenderProgress, SenderState, SongFixture, SongMix, SongState, SoundGroup, Sounds,
    StagedProtection, StagedRow, State, TimbreId, TrackContent, TrackPosition, TrackState, Vectors,
    VoiceId, after_turn, agree, content, ep, fresh_state, mp, music_reply, nz, roundtrip,
    silent_song, single_effect, song, vectors,
};
pub(crate) use frames::frame_vector;
pub(crate) use resident::resident_vector;
pub(crate) use retention::{echo_vector, history_vector};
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
fn fixture_cue(row: &EffectRow) -> CueId {
    match (&row.motion, row.group) {
        (Some(_), _) => CueId::Door,
        (None, SoundGroup::Action) => CueId::PlainSpin,
        (None, SoundGroup::Ambient) => CueId::BackgroundSilence,
        (None, SoundGroup::Contact) => CueId::Footstep,
    }
}
fn fixture_part_content(row: &EffectRow) -> EffectPartContent {
    EffectPartContent {
        spans: Vec::from_iter(std::iter::repeat_n(
            EffectSpan {
                duration: row.duration,
                pitch: row.pitch,
                timbre: TimbreId(0),
                motion: row.motion.clone(),
            },
            row.intro_parts.saturating_add(row.loop_parts).max(1),
        )),
        loop_start: if row.loop_parts > 0 {
            Some(row.intro_parts)
        } else {
            None
        },
    }
}
struct FixturePlayback {
    playback: Playback,
    history: ReleaseHistory,
}
fn fixture_playback(row: &EffectRow, cue: CueId, history: ReleaseHistory) -> FixturePlayback {
    match row.prepared_remaining {
        Some(remaining) => FixturePlayback {
            playback: Playback::Active {
                cue,
                parts: Vec::from([
                    fixture_part(0, remaining, EffectVoiceId::V7),
                    fixture_part(0, remaining, EffectVoiceId::V6),
                ]),
            },
            history,
        },
        None => unprepared_playback(row, cue, history),
    }
}
fn unprepared_playback(row: &EffectRow, cue: CueId, history: ReleaseHistory) -> FixturePlayback {
    if row.first_part == FirstPart::Finished {
        FixturePlayback {
            playback: Playback::Active {
                cue,
                parts: Vec::from([PartState::Finished, fixture_part(0, 1, EffectVoiceId::V6)]),
            },
            history: second_released(&history),
        }
    } else {
        FixturePlayback {
            playback: Playback::Prepared { cue },
            history,
        }
    }
}
fn second_released(history: &[ReleaseMemory]) -> ReleaseHistory {
    assert_ne!(history.get(1), None, "a second release memory");
    history
        .iter()
        .copied()
        .take(1)
        .chain([ReleaseMemory::Active(nz(1))])
        .chain(history.iter().copied().skip(2))
        .collect()
}
fn effect_fixture(row: &EffectRow) -> EffectFixture {
    let group = row.group;
    let cue = fixture_cue(row);
    let part = fixture_part_content(row);
    let parts = if row.motion.is_some() || row.first_part == FirstPart::Finished {
        2
    } else {
        1
    };
    let declared = release_fixture(
        &row.release,
        if group == SoundGroup::Contact { 2 } else { 1 },
    );
    let FixturePlayback { playback, history } = fixture_playback(row, cue, declared);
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
        content: single_effect(
            cue,
            EffectClip {
                parts: Vec::from_iter(std::iter::repeat_n(part, parts)),
            },
            Vec::new(),
        ),
        occupied: row.occupied.clone(),
    }
}
const fn release_memory(count: u8) -> ReleaseMemory {
    match NonZeroU8::new(count) {
        Some(active) => ReleaseMemory::Active(active),
        None => ReleaseMemory::Inactive,
    }
}
fn release_fixture(declared: &[ReleaseMemory], count: usize) -> ReleaseHistory {
    declared
        .iter()
        .copied()
        .chain(std::iter::repeat(ReleaseMemory::Inactive))
        .take(count)
        .collect()
}
fn with_line(sender: SenderCheckpoint, group: SoundGroup, line: Request) -> SenderCheckpoint {
    let request_lines = sender
        .request_lines
        .map(|key, held| if key == group { line } else { held });
    SenderCheckpoint {
        request_lines,
        ..sender
    }
}
fn with_group(state: State, group: SoundGroup, audio: &GroupState, line: Request) -> State {
    let groups = state
        .groups
        .map(|key, saved| if key == group { audio.clone() } else { saved });
    State {
        sender: with_line(state.sender, group, line),
        groups,
        ..state
    }
}
fn effect_state(fixture: &EffectFixture, mix: &SongMix) -> State {
    let line = Request::Cue(fixture.cue);
    let state = with_group(
        fresh_state(silent_song(mix)),
        fixture.group,
        &fixture.audio,
        line,
    );
    State {
        reservations: fixture.occupied.clone(),
        ..state
    }
}
fn active_parts(playback: &Playback) -> &[PartState] {
    match playback {
        Playback::Active { parts, .. } => parts,
        Playback::Empty | Playback::Prepared { .. } => &[],
    }
}

fn observed_voices(playback: &Playback) -> Vec<EffectVoiceId> {
    active_parts(playback)
        .iter()
        .filter_map(|part| match part {
            PartState::Live(live) => Some(live.voice),
            PartState::Finished => None,
        })
        .collect()
}
pub(crate) fn effect_vector(row: &EffectRow, mix: &SongMix) {
    let fixture = effect_fixture(row);
    let mut state = effect_state(&fixture, mix);
    for _ in 0..row.turns {
        state = after_turn(&state, &fixture.content, &[], ONE_EFFECT_TURN);
    }
    let audio = &state.groups[fixture.group];
    assert_ne!(
        audio.playback.active_cue(),
        None,
        "allocation has completed"
    );
    let id = &row.id;
    for (identity, part) in active_parts(&audio.playback).iter().enumerate() {
        if let PartState::Live(live) = part {
            check_live_part(row, audio, identity, live);
        }
    }
    if let Some(expected) = &row.after_voices {
        let voices = observed_voices(&audio.playback);
        assert_eq!(&voices, expected, "{id}");
    }
    agree(
        id,
        "after_owned",
        row.after_owned,
        audio.playback.owned_voices().len(),
    );
}
fn check_live_part(row: &EffectRow, audio: &GroupState, identity: usize, live: &LivePart) {
    let id = &row.id;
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
        audio
            .history
            .get(identity)
            .expect("a release memory for each part")
            .remaining(),
    );
    agree(
        id,
        "after_span",
        row.after_span,
        live.cursor.saturating_sub(1),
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
    let content = single_effect(cue, clip, Vec::new());
    let offer = EffectWork::Offer(EffectOffer::usual(cue));
    let group = SoundGroup::Ambient;
    state = after_turn(&state, &content, &[offer], ONE_EFFECT_TURN);
    state = after_turn(&state, &content, &[], ONE_EFFECT_TURN);
    assert_eq!(state.groups[group].reply, Request::Cue(cue));
    assert_eq!(state.groups[group].playback, Playback::Prepared { cue });

    state = after_turn(&state, &content, &[], ONE_EFFECT_TURN);
    assert_eq!(
        state.groups[group].playback.owned_voices(),
        BTreeSet::from([EffectVoiceId::V7])
    );
    for _ in 0..3 {
        state = after_turn(&state, &content, &[], ONE_EFFECT_TURN);
    }
    assert_eq!(
        state.groups[group].playback,
        Playback::Active {
            cue,
            parts: Vec::from([PartState::Finished]),
        }
    );
}
fn staged_content() -> Content {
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
    content(
        [CueId::Footstep, CueId::Door]
            .into_iter()
            .map(|cue| (cue, clip.clone()))
            .collect(),
        Vec::new(),
    )
}
fn staged_group(row: &StagedRow, playing: CueId) -> GroupState {
    GroupState {
        history: Vec::from_iter(std::iter::repeat_n(ReleaseMemory::Inactive, 2)),
        handled: row.handled,
        staged: row.staged,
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
    }
}
pub(crate) fn staged_vector(row: &StagedRow, mix: &SongMix) {
    let group = SoundGroup::Contact;
    let playing = if row.protection == StagedProtection::Protected {
        CueId::Door
    } else {
        CueId::Footstep
    };
    let content = staged_content();
    let fresh = fresh_state(silent_song(mix));
    let mut state = with_group(fresh, group, &staged_group(row, playing), row.staged);
    state = after_turn(&state, &content, &[], ONE_EFFECT_TURN);
    let audio = &state.groups[group];
    let id = &row.id;
    assert_eq!(audio.handled, row.after_handled, "{id}");
    assert_eq!(audio.reply, row.after_reply, "{id}");
    assert_eq!(audio.staged, state.sender.request_lines[group], "{id}");
    let decision = if matches!(audio.playback, Playback::Prepared { .. }) {
        Decision::Prepare
    } else {
        Decision::Continue
    };
    assert_eq!(row.decision, decision, "{id}");
}
