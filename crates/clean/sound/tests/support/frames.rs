use super::*;
fn progress_named(name: &str) -> SenderProgress {
    let turns = |value: &str| nz(value.parse().expect("delay turns"));
    match name.split_once(':') {
        None if name == "Ready" => SenderProgress::Ready,
        None => {
            assert_eq!(name, "AwaitClear");
            SenderProgress::AwaitClear
        }
        Some(("AwaitCue", cue)) => SenderProgress::AwaitCue(named_cue(cue)),
        Some(("ClearDelay", value)) => SenderProgress::ClearDelay(turns(value)),
        Some((kind, value)) => {
            assert_eq!(kind, "ResetDelay");
            SenderProgress::ResetDelay(turns(value))
        }
    }
}
fn queue_named(cues: &[CueId]) -> CueQueue {
    queue_of(cues.iter().copied())
}
const fn turns(count: u8) -> TurnCount {
    TurnCount::new(count).expect("at most two turns")
}
fn frame_cadence(step: &FrameStep) -> FrameCadence {
    let effects = if step.service == SenderService::Run {
        EffectCadence::AroundService {
            before: turns(step.before),
            after: turns(step.after),
        }
    } else {
        assert_eq!(step.before, 0, "no turn falls before a missing service");
        EffectCadence::WithoutService(turns(step.after))
    };
    FrameCadence {
        effects,
        music: turns(step.music),
    }
}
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
fn frame_song(row: &FrameRow, mix: &MixFixture) -> (SongState, Vec<TrackContent>) {
    let mix = row.mix.as_ref().unwrap_or(mix);
    let Some(tracks) = &row.tracks else {
        return (silent_song(mix), Vec::new());
    };
    song(tracks, mix)
}
fn frame_state(row: &FrameRow, mix: &MixFixture) -> (State, Vec<TrackContent>) {
    let (song, tracks) = frame_song(row, mix);
    let group = row.group;
    let mut state = fresh_state(song);
    state.sender.senders[group] = SenderState {
        queue: queue_named(&row.queue),
        progress: progress_named(&row.progress),
    };
    state.sender.request_lines[group] = request_named(&row.request);
    let audio = &mut state.groups[group];
    audio.staged = request_named(&row.staged);
    audio.handled = request_named(&row.handled);
    audio.reply = request_named(&row.reply);
    if let Some(alias) = row.resident_reply_alias {
        state.resident_music_reply.original_byte = alias;
        state.music_reply.original_byte = row.music_reply.expect("music reply");
    }
    (state, tracks)
}
fn check_frame_cut(expect: &FrameCut, state: &State, group: SoundGroup, label: &str) {
    assert_eq!(
        state.sender.senders[group].progress,
        progress_named(&expect.progress),
        "{label} progress"
    );
    assert_eq!(
        state.sender.senders[group].queue,
        queue_named(&expect.queue),
        "{label} queue"
    );
    assert_eq!(
        state.sender.request_lines[group],
        request_named(&expect.request),
        "{label} request"
    );
    let audio = &state.groups[group];
    assert_eq!(
        audio.staged,
        request_named(&expect.staged),
        "{label} staged"
    );
    assert_eq!(audio.reply, request_named(&expect.reply), "{label} reply");
    if let Some(expected) = &expect.notes {
        let notes: Vec<_> = state.song.tracks.iter().map(|t| t.note.0.get()).collect();
        assert_eq!(&notes, expected, "{label} notes");
    }
    if let Some(expected) = expect.music_reply {
        assert_eq!(
            state.music_reply.original_byte, expected,
            "{label} music reply"
        );
    }
}
pub fn frame_vector(row: &FrameRow, mix: &MixFixture) {
    let group = row.group;
    let (mut state, tracks) = frame_state(row, mix);
    let mut content = content(every_cue_clip(), tracks);
    let mut rows = Vec::<EffectBankRow>::from(content.effect_bank);
    for row in &mut rows {
        if row.occasion == EffectOccasion::Usual {
            row.allowance = 3;
        }
    }
    content.effect_bank = EffectBank::new(rows).unwrap();
    assert_eq!(row.frames.len(), row.expect.len());
    for (number, (step, expect)) in row.frames.iter().zip(&row.expect).enumerate() {
        let offers: Vec<_> = step
            .offers
            .iter()
            .map(|&cue| EffectWork::Offer(EffectOffer::usual(cue)))
            .collect();
        play(&mut state, &content, &offers, frame_cadence(step));
        let label = format!("{} frame {}", row.id, number.saturating_add(1));
        check_frame_cut(expect, &state, group, &label);
    }
}
