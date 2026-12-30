use sound::{GroupState, ResidentMusicReply, SenderCheckpoint};

use super::{
    BTreeMap, Content, CueId, EffectBank, EffectBankRow, EffectClip, EffectOccasion, EffectOffer,
    EffectPartContent, EffectSpan, EffectTurns, EffectWork, FrameCut, FrameRow, SenderState,
    SongFixture, SongMix, SoundGroup, State, TimbreId, after_turn, content, ep, fresh_state, nz,
    silent_song, song, vectors,
};
fn every_cue_clip() -> BTreeMap<CueId, EffectClip> {
    let clip = EffectClip {
        parts: Vec::from([EffectPartContent {
            spans: Vec::from([EffectSpan {
                duration: EffectTurns(nz(20)),
                pitch: ep(24),
                timbre: TimbreId(0),
                motion: None,
            }]),
            loop_start: None,
        }]),
    };
    [
        CueId::Footstep,
        CueId::PlainSpin,
        CueId::SpinEnded,
        CueId::Land,
        CueId::Beam,
        CueId::SamusSilence,
        CueId::BackgroundSilence,
        CueId::Door,
    ]
    .into_iter()
    .map(|cue| (cue, clip.clone()))
    .collect()
}
fn frame_song(row: &FrameRow, mix: &SongMix) -> SongFixture {
    let active_mix = row.mix.as_ref().unwrap_or(mix);
    match &row.tracks {
        Some(tracks) => song(tracks, active_mix),
        None => SongFixture {
            state: silent_song(active_mix),
            graphs: Vec::new(),
        },
    }
}
struct FrameFixture {
    state: State,
    content: Content,
}
fn frame_fixture(row: &FrameRow, mix: &SongMix) -> FrameFixture {
    let SongFixture {
        state: song,
        graphs,
    } = frame_song(row, mix);
    let state = frame_state(row, song);
    let base = content(every_cue_clip(), graphs);
    let rows = Vec::<EffectBankRow>::from(base.effect_bank);
    let effect_bank =
        EffectBank::new(&Vec::from_iter(rows.into_iter().map(frame_allowance))).unwrap();
    let content = Content {
        effect_bank,
        ..base
    };
    FrameFixture { state, content }
}

fn frame_state(row: &FrameRow, song: super::SongState) -> State {
    let initial = fresh_state(song);
    let group = row.group;
    let line = row.request;
    let sender = SenderCheckpoint {
        senders: initial
            .sender
            .senders
            .map(|slot, saved| frame_sender(row, slot, saved)),
        request_lines: initial
            .sender
            .request_lines
            .map(|slot, old| if slot == group { line } else { old }),
        current: initial.sender.current,
    };
    let groups = initial
        .groups
        .map(|slot, saved| frame_group(row, slot, saved));
    let addressed = State {
        sender,
        groups,
        ..initial
    };
    frame_music_reply(addressed, row)
}

fn frame_sender(row: &FrameRow, slot: SoundGroup, saved: SenderState) -> SenderState {
    if slot == row.group {
        SenderState {
            queue: row.queue.clone(),
            progress: row.progress.clone(),
        }
    } else {
        saved
    }
}

fn frame_group(row: &FrameRow, slot: SoundGroup, saved: GroupState) -> GroupState {
    if slot == row.group {
        GroupState {
            staged: row.staged,
            handled: row.handled,
            reply: row.reply,
            ..saved
        }
    } else {
        saved
    }
}

fn frame_music_reply(state: State, row: &FrameRow) -> State {
    let Some(alias) = row.resident_reply_alias else {
        return state;
    };
    let State {
        music_reply,
        resident_music_reply,
        ..
    } = state;
    State {
        resident_music_reply: ResidentMusicReply {
            original_byte: alias,
            ..resident_music_reply
        },
        music_reply: ResidentMusicReply {
            original_byte: row.music_reply.expect("music reply"),
            ..music_reply
        },
        ..state
    }
}

fn frame_allowance(entry: EffectBankRow) -> EffectBankRow {
    let allowance = if entry.occasion == EffectOccasion::Usual {
        3
    } else {
        entry.allowance
    };
    EffectBankRow { allowance, ..entry }
}

fn check_frame_cut(expect: &FrameCut, state: &State, group: SoundGroup, label: &str) {
    assert_eq!(
        state.sender.senders[group].progress, expect.progress,
        "{label} progress"
    );
    assert_eq!(
        state.sender.senders[group].queue, expect.queue,
        "{label} queue"
    );
    assert_eq!(
        state.sender.request_lines[group], expect.request,
        "{label} request"
    );
    let audio = &state.groups[group];
    assert_eq!(audio.staged, expect.staged, "{label} staged");
    assert_eq!(audio.reply, expect.reply, "{label} reply");
    if let Some(expected) = &expect.notes {
        let notes: Vec<u8> = state.song.tracks.iter().map(|t| t.note.turns()).collect();
        assert_eq!(&notes, expected, "{label} notes");
    }
    if let Some(expected) = expect.music_reply {
        assert_eq!(
            state.music_reply.original_byte, expected,
            "{label} music reply"
        );
    }
}
pub(crate) fn frame_vector(row: &FrameRow, mix: &SongMix) {
    if let Some(source) = &row.source {
        assert_ne!(source.trim().len(), 0, "{} has an empty source", row.id);
    }
    let group = row.group;
    let FrameFixture {
        state: first,
        content,
    } = frame_fixture(row, mix);
    let mut state = first;
    for (number, step) in row.frames.iter().enumerate() {
        let offers = Vec::from_iter(
            step.offers
                .iter()
                .map(|&cue| EffectWork::Offer(EffectOffer::usual(cue))),
        );
        state = after_turn(&state, &content, &offers, step.cadence);
        let label = format!("{} frame {}", row.id, number.saturating_add(1));
        check_frame_cut(&step.expect, &state, group, &label);
    }
}

const SINGLE_FRAME: &str = r#"
id = "F-one-step"
group = "Contact"
progress = "Ready"
queue = ["Footstep"]
request = "Absent"
staged = "Absent"
handled = "Absent"
reply = "Absent"
[[frames]]
offers = []
cadence = { effects = { AroundService = { before = 0, after = 1 } }, music = 0 }
expect = { progress = { AwaitCue = "Footstep" }, queue = [], request = { Cue = "Footstep" }, staged = { Cue = "Footstep" }, reply = "Absent" }
"#;

#[test]
fn decodes_and_runs_one_frame() {
    let row = toml::from_str(SINGLE_FRAME).unwrap();
    frame_vector(&row, &vectors().fixture_mix);
}

#[test]
#[should_panic(expected = "F-one-step frame 1 progress")]
fn wrong_frame_expectation_fails_at_its_cut() {
    let raw = SINGLE_FRAME.replace(r#"{ AwaitCue = "Footstep" }"#, r#""Ready""#);
    let row = toml::from_str(&raw).unwrap();
    frame_vector(&row, &vectors().fixture_mix);
}

#[test]
fn frame_fixture_requires_a_paired_step_and_typed_values() {
    let (start, _) = SINGLE_FRAME.split_once("[[frames]]").unwrap();
    let (without_expect, _) = SINGLE_FRAME.split_once("expect =").unwrap();
    for (raw, expected_error) in [
        (format!("{start}frames = []"), "expected at least one entry"),
        (without_expect.to_owned(), "missing field `expect`"),
        (
            SINGLE_FRAME
                .lines()
                .filter(|line| !line.starts_with("cadence ="))
                .collect::<Vec<&str>>()
                .join("\n"),
            "missing field `cadence`",
        ),
        (
            SINGLE_FRAME.replace(r#"{ AwaitCue = "Footstep" }"#, "{ ClearDelay = 0 }"),
            "a nonzero u8",
        ),
        (
            SINGLE_FRAME.replace(r#"{ AwaitCue = "Footstep" }"#, r#""AwaitCue:Footstep""#),
            "unknown variant",
        ),
        (
            SINGLE_FRAME.replace("before = 0", "before = 3"),
            "lies outside its range, 0 to 2",
        ),
    ] {
        let error = toml::from_str::<FrameRow>(&raw).err().unwrap();
        assert_ne!(error.to_string().find(expected_error), None, "{error}");
    }
}
