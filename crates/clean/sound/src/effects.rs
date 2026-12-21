use crate::audio::{
    CueId, EffectClip, EffectPartContent, EffectSpan, EffectVoiceId, GroupState, LivePart,
    PartState, Playback, ReleaseMemory, Request, VoiceId, count_down,
};
use crate::pitch::EffectPitch;
use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU8;
const POOL: [EffectVoiceId; 6] = [
    EffectVoiceId::V7,
    EffectVoiceId::V6,
    EffectVoiceId::V5,
    EffectVoiceId::V4,
    EffectVoiceId::V3,
    EffectVoiceId::V2,
];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EffectTurnError {
    MissingClip(CueId),
    PartMismatch(CueId),
    InsufficientVoices(CueId),
}

pub fn turn(
    group: &mut GroupState,
    clips: &BTreeMap<CueId, EffectClip>,
    occupied: &BTreeSet<EffectVoiceId>,
    echo_voices: &mut BTreeSet<VoiceId>,
) -> Result<(), EffectTurnError> {
    let next = staged_selection(group);
    group.handled = group.staged;
    if let Some(cue) = next {
        clips.get(&cue).ok_or(EffectTurnError::MissingClip(cue))?;
        group.playback = Playback::Prepared { cue };
        return Ok(());
    }
    play(group, clips, occupied, echo_voices)
}
fn staged_selection(group: &GroupState) -> Option<CueId> {
    match group.staged {
        Request::Cue(cue) if group.staged != group.handled && !protected(&group.playback) => {
            Some(cue)
        }
        Request::Absent | Request::Cue(_) => None,
    }
}
fn protected(playback: &Playback) -> bool {
    match playback {
        Playback::Prepared { cue } => *cue == CueId::Door,
        Playback::Active { cue, parts } => {
            *cue == CueId::Door && parts.iter().any(|part| matches!(part, PartState::Live(_)))
        }
        Playback::Empty => false,
    }
}
fn play(
    group: &mut GroupState,
    clips: &BTreeMap<CueId, EffectClip>,
    occupied: &BTreeSet<EffectVoiceId>,
    echo_voices: &mut BTreeSet<VoiceId>,
) -> Result<(), EffectTurnError> {
    let cue = match group.playback {
        Playback::Empty => return Ok(()),
        Playback::Prepared { cue } | Playback::Active { cue, .. } => cue,
    };
    let clip = clips.get(&cue).ok_or(EffectTurnError::MissingClip(cue))?;
    if matches!(group.playback, Playback::Prepared { .. }) {
        let parts = allocate(clip.parts.len(), occupied, echo_voices)
            .ok_or(EffectTurnError::InsufficientVoices(cue))?;
        group.playback = Playback::Active { cue, parts };
    }
    if let Playback::Active { parts, .. } = &mut group.playback {
        if parts.len() != clip.parts.len() || parts.len() > group.history.len() {
            return Err(EffectTurnError::PartMismatch(cue));
        }
        for (index, part) in parts.iter_mut().enumerate() {
            let graph = clip
                .parts
                .get(index)
                .ok_or(EffectTurnError::PartMismatch(cue))?;
            let release = group
                .history
                .get_mut(index)
                .ok_or(EffectTurnError::PartMismatch(cue))?;
            advance_part(part, release, graph);
        }
    }
    Ok(())
}
fn allocate(
    count: usize,
    occupied: &BTreeSet<EffectVoiceId>,
    echo_voices: &mut BTreeSet<VoiceId>,
) -> Option<Vec<PartState>> {
    let voices: Vec<_> = POOL
        .into_iter()
        .filter(|voice| !occupied.contains(voice))
        .take(count)
        .collect();
    if voices.len() != count {
        return None;
    }
    for voice in &voices {
        echo_voices.remove(&VoiceId::Effect(*voice));
    }
    Some(
        voices
            .into_iter()
            .map(|voice| {
                PartState::Live(LivePart {
                    voice,
                    cursor: 0,
                    instruction: 1,
                    pitch: EffectPitch::PRENOTE,
                    fraction: 0,
                    motion: None,
                })
            })
            .collect(),
    )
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
const fn hold_release(live: &mut LivePart, release: &mut ReleaseMemory) -> bool {
    let left = match *release {
        ReleaseMemory::Inactive => {
            live.instruction = 1;
            NonZeroU8::MIN
        }
        ReleaseMemory::Active(count) => {
            let Some(left) = count_down(count) else {
                return false;
            };
            left
        }
    };
    *release = ReleaseMemory::Active(left);
    true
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

#[cfg(test)]
mod tests;
