use super::records::HistoryStep;
use super::{
    BTreeSet, Content, CueId, EchoRow, EffectClip, EffectPartContent, EffectSpan, EffectVoiceId,
    GroupState, HistoryAction, HistoryRow, MusicEvent, MusicTurns, ONE_EFFECT_TURN, ONE_MUSIC_TURN,
    PartState, Playback, ReleaseHistory, ReleaseMemory, Request, SERVICE_ONLY, SongFixture,
    SongState, SoundGroup, State, TrackContent, TrackPosition, TrackState, Vectors, VoiceId,
    after_turn, content, fresh_state, mp, nz, observed_voices, release_memory, single_effect, song,
    vectors, with_group, with_line,
};
const GROUP: SoundGroup = SoundGroup::Contact;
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
struct FootstepFixture {
    state: State,
    tracks: Vec<TrackContent>,
}

fn prepared_footstep(root: &Vectors, retained: ReleaseHistory) -> FootstepFixture {
    let SongFixture {
        state: song,
        graphs: tracks,
    } = song(&root.progress.first().tracks, &root.fixture_mix);
    let prepared = GroupState {
        history: retained,
        handled: Request::Cue(CueId::Footstep),
        staged: Request::Cue(CueId::Footstep),
        reply: Request::Absent,
        playback: Playback::Prepared {
            cue: CueId::Footstep,
        },
    };
    let state = with_group(
        fresh_state(song),
        GROUP,
        &prepared,
        Request::Cue(CueId::Footstep),
    );
    FootstepFixture { state, tracks }
}
fn staged(state: State, cue: CueId) -> State {
    let line = Request::Cue(cue);
    let groups = state
        .groups
        .map(|group, saved| staged_slot(group, saved, line));
    State {
        sender: with_line(state.sender, GROUP, line),
        groups,
        ..state
    }
}
fn staged_slot(group: SoundGroup, saved: GroupState, line: Request) -> GroupState {
    if group == GROUP {
        GroupState {
            staged: line,
            ..saved
        }
    } else {
        saved
    }
}
#[derive(Default)]
struct HistoryPreparation {
    stage_before_play: Option<CueId>,
    reserve_after_play: Option<EffectVoiceId>,
}

impl HistoryPreparation {
    fn for_step(action: HistoryAction, i: usize, door_external_voice: EffectVoiceId) -> Self {
        match action {
            HistoryAction::AllocatePrior => {
                assert_eq!(i, 0);
                Self::default()
            }
            HistoryAction::Advance => Self::default(),
            HistoryAction::PrepareOne => Self {
                stage_before_play: Some(CueId::Land),
                reserve_after_play: None,
            },
            HistoryAction::PrepareDoor => Self {
                stage_before_play: Some(CueId::Door),
                reserve_after_play: Some(door_external_voice),
            },
        }
    }
}

pub(crate) fn history_vector(row: &HistoryRow, root: &Vectors) {
    let FootstepFixture {
        state: prepared,
        tracks,
    } = prepared_footstep(root, row.initial_history.clone());
    let clips = content(
        [CueId::Footstep, CueId::Land, CueId::Door]
            .into_iter()
            .zip([
                clip(Vec::from_iter(std::iter::repeat_n(
                    row.prior_span.clone(),
                    row.prior_parts,
                ))),
                clip(Vec::from([row.one_span.clone()])),
                clip(row.door_spans.clone()),
            ])
            .collect(),
        tracks,
    );
    let run = HistoryRun {
        id: row.id.clone(),
        door_external_voice: row.door_external_voice,
        clips,
    };
    let _ = row
        .steps
        .iter()
        .enumerate()
        .fold(prepared, |state, (i, step)| run.played(state, i, step));
}
struct HistoryRun {
    id: String,
    door_external_voice: EffectVoiceId,
    clips: Content,
}
impl HistoryRun {
    fn played(&self, start: State, i: usize, step: &HistoryStep) -> State {
        let preparation = HistoryPreparation::for_step(step.action, i, self.door_external_voice);
        let mut state = match preparation.stage_before_play {
            Some(cue) => staged(start, cue),
            None => start,
        };
        state = after_turn(&state, &self.clips, &[], ONE_EFFECT_TURN);
        if let Some(voice) = preparation.reserve_after_play {
            let _ = state.reservations.insert(voice);
        }
        let audio = &state.groups[GROUP];
        let label = format!("{} step {i}", self.id);
        assert_eq!(audio.history, step.expect.history, "{label}");
        assert_eq!(
            audio.playback.owned_voices().len(),
            step.expect.owned,
            "{label}"
        );
        state
    }
}
pub(crate) fn echo_vector(row: &EchoRow, root: &Vectors) {
    let FootstepFixture {
        state: prepared,
        tracks,
    } = prepared_footstep(root, row.release_history.clone());
    let mut state = prepared;
    state.song.mix.echo_voices.clone_from(&row.initial_echo);
    state.reservations.clone_from(&row.external_voices);
    let footstep = clip(Vec::from_iter(std::iter::repeat_n(
        row.span.clone(),
        row.parts,
    )));
    let effect_content = single_effect(CueId::Footstep, footstep.clone(), tracks);
    for turn in 0..row.turns {
        state = after_turn(&state, &effect_content, &[], ONE_EFFECT_TURN);
        assert_eq!(state.song.mix.echo_voices, row.after_echo);
        if turn == 0 {
            let acquired = observed_voices(&state.groups[GROUP].playback);
            assert_eq!(acquired, row.after_voices);
        }
    }
    assert_eq!(
        state.groups[GROUP].playback.owned_voices().len(),
        0,
        "state.groups[GROUP].playback.owned_voices() must be empty"
    );
    reselect_echo(&row.reselect_echo, state, footstep);
}
fn echo_selection(reselected: &BTreeSet<VoiceId>) -> TrackContent {
    TrackContent {
        phrases: Vec::from([Vec::from([
            MusicEvent::EchoMix {
                voices: reselected.clone(),
                left: 1,
                right: 1,
            },
            MusicEvent::Tone(mp(24)),
            MusicEvent::Complete,
        ])]),
    }
}
fn reselect_echo(reselected: &BTreeSet<VoiceId>, initial: State, footstep: EffectClip) {
    let reservations = initial.reservations.clone();
    let groups = initial.groups.clone();
    let selecting = echo_selection(reselected);
    let saved_song = initial.song;
    let tracks = saved_song
        .tracks
        .into_iter()
        .map(|track| TrackState {
            note: MusicTurns(nz(1)),
            position: TrackPosition::Root { cursor: 0 },
            ..track
        })
        .collect();
    let song = SongState {
        tracks,
        ..saved_song
    };
    let mut state = State { song, ..initial };
    let music_content = single_effect(
        CueId::Footstep,
        footstep,
        Vec::from_iter(std::iter::repeat_n(selecting, state.song.tracks.len())),
    );
    state = after_turn(&state, &music_content, &[], ONE_MUSIC_TURN);
    assert_eq!(&state.song.mix.echo_voices, reselected);
    assert_eq!(state.reservations, reservations);
    assert_eq!(state.groups, groups);
}
fn dormant_playbacks() -> [Playback; 3] {
    [
        Playback::Empty,
        Playback::Prepared {
            cue: CueId::Footstep,
        },
        Playback::Active {
            cue: CueId::Footstep,
            parts: Vec::from([PartState::Finished]),
        },
    ]
}
#[test]
fn restoring_and_idle_frames_keep_caller_supplied_dormant_history() {
    let root = vectors();
    let row = root.effect_echo.first();
    let footstep = clip(Vec::from([row.span.clone()]));
    for count in 0u8..=u8::MAX {
        let retained = release_memory(count);
        for playback in dormant_playbacks() {
            let FootstepFixture {
                state: initial,
                tracks,
            } = prepared_footstep(&root, Vec::from([ReleaseMemory::Inactive, retained]));
            let content = single_effect(CueId::Footstep, footstep.clone(), tracks);
            let song = initial.song.clone();
            let restored_groups = initial.groups.map(|group, saved| match group {
                GROUP => GroupState {
                    playback: playback.clone(),
                    ..saved
                },
                SoundGroup::Action | SoundGroup::Ambient => GroupState {
                    history: Vec::from([retained]),
                    ..saved
                },
            });
            let mut state = State {
                groups: restored_groups,
                ..initial
            };
            let groups = state.groups.clone();
            state = after_turn(&state, &content, &[], SERVICE_ONLY);
            assert_eq!(state.groups, groups);
            assert_eq!(state.song, song);
        }
    }
}

const SINGLE_HISTORY_STEP: &str = r#"
id = "H-one-step"
initial_history = [{ Active = 1 }, { Active = 1 }]
prior_parts = 1
prior_span = { duration = 1, pitch = 24, timbre = 0 }
one_span = { duration = 1, pitch = 24, timbre = 0 }
door_spans = [{ duration = 255, pitch = 13, timbre = 0 }]
door_external_voice = "V7"
[[steps]]
action = "AllocatePrior"
expect = { history = ["Inactive", { Active = 1 }], owned = 1 }
"#;

#[test]
fn decodes_and_runs_one_history_step() {
    let row = toml::from_str(SINGLE_HISTORY_STEP).unwrap();
    history_vector(&row, &vectors());
}

#[test]
#[should_panic(expected = "H-one-step step 0")]
fn wrong_history_expectation_fails_at_its_cut() {
    let raw = SINGLE_HISTORY_STEP.replace("owned = 1", "owned = 0");
    let row = toml::from_str(&raw).unwrap();
    history_vector(&row, &vectors());
}

#[test]
fn history_fixture_requires_a_paired_step() {
    let (start, _) = SINGLE_HISTORY_STEP.split_once("[[steps]]").unwrap();
    let (without_expect, _) = SINGLE_HISTORY_STEP.split_once("expect =").unwrap();
    for (raw, expected_error) in [
        (format!("{start}steps = []"), "expected at least one entry"),
        (without_expect.to_owned(), "missing field `expect`"),
        (
            SINGLE_HISTORY_STEP.replace("action = \"AllocatePrior\"\n", ""),
            "missing field `action`",
        ),
    ] {
        let error = toml::from_str::<HistoryRow>(&raw).err().unwrap();
        assert_ne!(error.to_string().find(expected_error), None, "{error}");
    }
}
