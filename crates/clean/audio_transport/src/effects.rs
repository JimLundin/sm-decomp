use core::num;
use std::collections::BTreeSet;
use types::audio::{
    CueBank, EffectPartContent, EffectSpan, EffectVoiceId, GroupState, LivePart, PartState,
    Playback, Protection, ReleaseMemory, Request, VoiceId, count_down,
};
const POOL: [EffectVoiceId; 6] = [
    EffectVoiceId::V7,
    EffectVoiceId::V6,
    EffectVoiceId::V5,
    EffectVoiceId::V4,
    EffectVoiceId::V3,
    EffectVoiceId::V2,
];
pub fn turn(
    group: &mut GroupState,
    cues: &CueBank,
    occupied: &BTreeSet<EffectVoiceId>,
    echo_voices: &mut BTreeSet<VoiceId>,
) {
    if group.staged != group.handled {
        group.handled = group.staged;
        if let Request::Cue(cue) = group.staged
            && !protected(&group.playback, cues)
        {
            group.playback = Playback::Prepared { cue };
            return;
        }
    }
    play(
        &mut group.playback,
        &mut group.history,
        cues,
        occupied,
        echo_voices,
    );
}
fn protected(playback: &Playback, cues: &CueBank) -> bool {
    let cue = match playback {
        Playback::Prepared { cue } => cue,
        Playback::Active { cue, parts }
            if parts.iter().any(|part| matches!(part, PartState::Live(_))) =>
        {
            cue
        }
        Playback::Empty | Playback::Active { .. } => return false,
    };
    cues.get(cue)
        .is_some_and(|row| row.protection == Protection::Protected)
}
fn play(
    playback: &mut Playback,
    history: &mut [ReleaseMemory],
    cues: &CueBank,
    occupied: &BTreeSet<EffectVoiceId>,
    echo_voices: &mut BTreeSet<VoiceId>,
) {
    let cue = match *playback {
        Playback::Prepared { cue } | Playback::Active { cue, .. } => cue,
        Playback::Empty => return,
    };
    let Some(clip) = cues.get(&cue).and_then(|row| row.clip.as_ref()) else {
        return;
    };
    if matches!(playback, Playback::Prepared { .. }) {
        let parts = allocate(clip.parts.len(), occupied, echo_voices);
        *playback = Playback::Active { cue, parts };
    }
    let Playback::Active { parts, .. } = playback else {
        return;
    };
    for ((part, graph), release) in parts.iter_mut().zip(&clip.parts).zip(history) {
        advance_part(part, release, graph);
    }
}
fn allocate(
    count: usize,
    occupied: &BTreeSet<EffectVoiceId>,
    echo_voices: &mut BTreeSet<VoiceId>,
) -> Vec<PartState> {
    let voices: Vec<_> = POOL
        .into_iter()
        .filter(|voice| !occupied.contains(voice))
        .take(count)
        .collect();
    for voice in &voices {
        echo_voices.remove(&VoiceId::Effect(*voice));
    }
    voices
        .into_iter()
        .map(|voice| {
            PartState::Live(LivePart {
                voice,
                cursor: 0,
                instruction: 1,
                pitch: crate::EffectPitch::PRENOTE,
                fraction: 0,
                motion: None,
            })
        })
        .collect()
}
fn advance_part(part: &mut PartState, release: &mut ReleaseMemory, graph: &EffectPartContent) {
    let PartState::Live(live) = part else {
        return;
    };
    live.instruction = live.instruction.wrapping_sub(1);
    if live.instruction != 0 {
        motion(live);
        return;
    }
    if live.motion.is_none() && hold_release(live, release) {
        return;
    }
    *release = ReleaseMemory::Inactive;
    match next_span(live, graph) {
        Some((index, span)) => start_span(live, index, span),
        None => *part = PartState::Finished,
    }
}
fn hold_release(live: &mut LivePart, release: &mut ReleaseMemory) -> bool {
    match *release {
        ReleaseMemory::Inactive => {
            *release = ReleaseMemory::Active(num::NonZeroU8::MIN);
            live.instruction = 1;
            true
        }
        ReleaseMemory::Active(count) => count_down(count).is_some_and(|left| {
            *release = ReleaseMemory::Active(left);
            true
        }),
    }
}
fn next_span<'a>(live: &LivePart, graph: &'a EffectPartContent) -> Option<(usize, &'a EffectSpan)> {
    let index = if live.cursor < graph.spans.len() {
        live.cursor
    } else {
        graph.loop_start?
    };
    graph.spans.get(index).map(|span| (index, span))
}
fn start_span(live: &mut LivePart, index: usize, span: &EffectSpan) {
    live.cursor = index.saturating_add(1);
    live.instruction = span.duration.0.get();
    live.pitch = span.pitch;
    live.fraction = 0;
    live.motion.clone_from(&span.motion);
    motion(live);
}
fn motion(live: &mut LivePart) {
    let Some(slide) = &live.motion else {
        return;
    };
    let sum = u16::from(live.fraction).saturating_add(u16::from(slide.speed.get()));
    let [fraction, semitones] = sum.to_le_bytes();
    live.fraction = fraction;
    live.pitch = live.pitch.carry(semitones);
    if live.pitch.get() >= slide.target.get() {
        live.motion = None;
    }
}
