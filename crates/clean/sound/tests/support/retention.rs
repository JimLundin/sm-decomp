use super::*;
const GROUP: SoundGroup = SoundGroup::Contact;
fn history(counts: &[u8]) -> ReleaseHistory {
    counts.iter().copied().map(release_memory).collect()
}
fn span(fixture: &SpanFixture) -> EffectSpan {
    EffectSpan {
        duration: EffectTurns(nz(fixture.duration)),
        pitch: ep(fixture.pitch),
        timbre: TimbreId(fixture.timbre),
        motion: fixture.motion.as_ref().map(|motion| PitchMotion {
            speed: nz(motion.speed),
            target: ep(motion.target),
        }),
    }
}
fn clip(spans: Vec<EffectSpan>) -> EffectClip {
    EffectClip {
        parts: spans
            .into_iter()
            .map(|s| EffectPartContent {
                spans: Vec::from([s]),
                loop_start: None,
            })
            .collect(),
    }
}
fn prepared_footstep(root: &Vectors, retained: ReleaseHistory) -> (State, Vec<TrackContent>) {
    let (song, tracks) = song(&root.progress[0].tracks, &root.fixture_mix);
    let mut state = fresh_state(song);
    state.groups[GROUP] = GroupState {
        history: retained,
        handled: Request::Cue(CueId::Footstep),
        staged: Request::Cue(CueId::Footstep),
        reply: Request::Absent,
        playback: Playback::Prepared {
            cue: CueId::Footstep,
        },
    };
    state.sender.request_lines[GROUP] = Request::Cue(CueId::Footstep);
    (state, tracks)
}
fn stage(state: &mut State, cue: CueId) {
    state.sender.request_lines[GROUP] = Request::Cue(cue);
    state.groups[GROUP].staged = Request::Cue(cue);
}
pub fn history_vector(row: &HistoryRow, root: &Vectors) {
    let (mut state, tracks) = prepared_footstep(root, history(&row.initial_history));
    let content = content(
        BTreeMap::from([
            (
                CueId::Footstep,
                clip(Vec::from_iter(std::iter::repeat_n(
                    span(&row.prior_span),
                    row.prior_parts,
                ))),
            ),
            (CueId::Land, clip(Vec::from([span(&row.one_span)]))),
            (CueId::Door, clip(row.door_spans.iter().map(span).collect())),
        ]),
        tracks,
    );
    assert_eq!(row.steps.len(), row.history.len());
    assert_eq!(row.steps.len(), row.owned.len());
    let expected = row.history.iter().zip(&row.owned);
    for (i, (step, (counts, &owned))) in row.steps.iter().zip(expected).enumerate() {
        match step {
            Step::AllocatePrior => assert_eq!(i, 0),
            Step::Advance => {}
            Step::PrepareOne => stage(&mut state, CueId::Land),
            Step::PrepareDoor => stage(&mut state, CueId::Door),
        }
        play(&mut state, &content, &[], ONE_EFFECT_TURN);
        if matches!(step, Step::PrepareDoor) {
            state
                .reservations
                .insert(effect_voice(row.door_external_voice));
        }
        let audio = &state.groups[GROUP];
        let label = format!("{} step {i}", row.id);
        assert_eq!(audio.history, history(counts), "{label}");
        assert_eq!(audio.playback.owned_voices().len(), owned, "{label}");
    }
}
pub fn echo_vector(row: &EchoRow, root: &Vectors) {
    let (mut state, tracks) = prepared_footstep(root, history(&row.release_history));
    state.song.mix.echo_voices = voices(&row.initial_echo);
    state.reservations = effect_voices(&row.external_voices);
    let effects = BTreeMap::from([(
        CueId::Footstep,
        clip(Vec::from_iter(std::iter::repeat_n(
            span(&row.span),
            row.parts,
        ))),
    )]);
    let effect_content = content(effects.clone(), tracks);
    for turn in 0..row.turns {
        play(&mut state, &effect_content, &[], ONE_EFFECT_TURN);
        assert_eq!(state.song.mix.echo_voices, voices(&row.after_echo));
        if turn == 0 {
            let acquired: Vec<_> = live_parts(&state.groups[GROUP].playback)
                .into_iter()
                .map(|(_, live)| live.voice)
                .collect();
            let expected: Vec<_> = row.after_voices.iter().copied().map(effect_voice).collect();
            assert_eq!(acquired, expected);
        }
    }
    assert!(state.groups[GROUP].playback.owned_voices().is_empty());
    reselect_echo(&row.reselect_echo, &mut state, effects);
}
fn reselect_echo(reselected: &[u8], state: &mut State, effects: BTreeMap<CueId, EffectClip>) {
    let reservations = state.reservations.clone();
    let groups = state.groups.clone();
    let selecting = TrackContent {
        phrases: Vec::from([Vec::from([
            MusicEvent::EchoMix {
                voices: voices(reselected),
                left: 1,
                right: 1,
            },
            MusicEvent::Tone(mp(24)),
            MusicEvent::Complete,
        ])]),
    };
    for track in &mut state.song.tracks {
        track.note = MusicTurns(nz(1));
        track.position = TrackPosition::Root { cursor: 0 };
    }
    let music_content = content(effects, vec![selecting; state.song.tracks.len()]);
    play(state, &music_content, &[], ONE_MUSIC_TURN);
    assert_eq!(state.song.mix.echo_voices, voices(reselected));
    assert_eq!(state.reservations, reservations);
    assert_eq!(state.groups, groups);
}
#[test]
fn restoring_and_idle_frames_keep_caller_supplied_dormant_history() {
    let root = vectors();
    let row = &root.effect_echo[0];
    let effects = BTreeMap::from([(CueId::Footstep, clip(vec![span(&row.span)]))]);
    for count in 0u8..=u8::MAX {
        let retained = release_memory(count);
        for playback in [
            Playback::Empty,
            Playback::Prepared {
                cue: CueId::Footstep,
            },
            Playback::Active {
                cue: CueId::Footstep,
                parts: Vec::from([PartState::Finished]),
            },
        ] {
            let (mut state, tracks) =
                prepared_footstep(&root, Vec::from([ReleaseMemory::Inactive, retained]));
            let content = content(effects.clone(), tracks);
            let song = state.song.clone();
            state.groups[GROUP].playback = playback;
            state.groups[SoundGroup::Action].history = Vec::from([retained]);
            state.groups[SoundGroup::Ambient].history = Vec::from([retained]);
            let groups = state.groups.clone();
            play(&mut state, &content, &[], SERVICE_ONLY);
            assert_eq!(state.groups, groups);
            assert_eq!(state.song, song);
        }
    }
}
