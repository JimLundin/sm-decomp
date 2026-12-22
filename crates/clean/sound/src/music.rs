use crate::audio::{
    Loudness, LoudnessRamp, MusicEvent, MusicTurns, SongMix, SongState, TrackContent,
    TrackPosition, TrackState, count_down,
};
use std::num::NonZeroU8;
const FRACTIONS: u16 = 256;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pass {
    Sounding,
    RootCompleted,
}
#[derive(Clone, Debug)]
pub(crate) struct AdmittedTrack<'a> {
    pub(crate) state: TrackState,
    pub(crate) graph: &'a TrackContent,
}

#[derive(Clone, Debug)]
pub(crate) struct AdmittedSong<'a> {
    pub(crate) tracks: Vec<AdmittedTrack<'a>>,
    pub(crate) mix: SongMix,
}

impl From<AdmittedSong<'_>> for SongState {
    fn from(song: AdmittedSong<'_>) -> Self {
        Self {
            tracks: song.tracks.into_iter().map(|track| track.state).collect(),
            mix: song.mix,
        }
    }
}

pub(crate) fn turn(song: &mut AdmittedSong<'_>) {
    let AdmittedSong { tracks, mix } = song;
    for track in tracks.iter_mut() {
        if progress(&mut track.state, track.graph, mix) == Pass::RootCompleted {
            restart(tracks, mix);
            break;
        }
    }
    for track in tracks {
        advance_ramp(&mut track.state);
    }
}

fn restart(tracks: &mut [AdmittedTrack<'_>], mix: &mut SongMix) {
    for AdmittedTrack { state, graph } in tracks {
        state.position = TrackPosition::Root { cursor: 0 };
        state.ramp = None;
        let _ = consume(state, graph, mix);
    }
}
fn progress(track: &mut TrackState, graph: &TrackContent, mix: &mut SongMix) -> Pass {
    let Some(left) = count_down(track.note.0) else {
        return consume(track, graph, mix);
    };
    track.note = MusicTurns(left);
    track.release = track.release.saturating_sub(1);
    Pass::Sounding
}
fn consume(track: &mut TrackState, graph: &TrackContent, mix: &mut SongMix) -> Pass {
    while let Some(event) = event_at(graph, &track.position) {
        if let Some(end) = take(track, mix, event) {
            return end;
        }
    }
    Pass::RootCompleted
}
fn take(track: &mut TrackState, mix: &mut SongMix, event: &MusicEvent) -> Option<Pass> {
    match event {
        MusicEvent::Repeat { phrase, count } => {
            enter_phrase(&mut track.position, *phrase, *count);
            None
        }
        MusicEvent::Complete => complete_phrase(&mut track.position),
        MusicEvent::Tone(_) | MusicEvent::Sustain => {
            apply(track, mix, event);
            next_event(&mut track.position);
            start_note(track);
            Some(Pass::Sounding)
        }
        MusicEvent::Timing { .. }
        | MusicEvent::Loudness(_)
        | MusicEvent::Ramp { .. }
        | MusicEvent::MasterLoudness(_)
        | MusicEvent::Timbre(_)
        | MusicEvent::Offset(_)
        | MusicEvent::Percussion(_)
        | MusicEvent::EchoMix { .. }
        | MusicEvent::EchoSpace { .. } => {
            apply(track, mix, event);
            next_event(&mut track.position);
            None
        }
    }
}
fn start_note(track: &mut TrackState) {
    track.note = track.duration;
    let scaled = u16::from(track.duration.0.get()).saturating_mul(u16::from(track.articulation));
    let [release, _] = scaled.to_be_bytes();
    track.release = release.max(1);
}
fn event_at<'a>(graph: &'a TrackContent, position: &TrackPosition) -> Option<&'a MusicEvent> {
    let (phrase, cursor) = match position {
        TrackPosition::Root { cursor } => (0, *cursor),
        TrackPosition::Repeated { phrase, cursor, .. } => (*phrase, *cursor),
    };
    graph
        .phrases
        .get(phrase)
        .and_then(|events| events.get(cursor))
}
const fn next_event(position: &mut TrackPosition) {
    match position {
        TrackPosition::Root { cursor } | TrackPosition::Repeated { cursor, .. } => {
            *cursor = cursor.saturating_add(1);
        }
    }
}
const fn enter_phrase(position: &mut TrackPosition, phrase: usize, count: NonZeroU8) {
    let continuation = match position {
        TrackPosition::Root { cursor } | TrackPosition::Repeated { cursor, .. } => {
            cursor.saturating_add(1)
        }
    };
    *position = TrackPosition::Repeated {
        phrase,
        cursor: 0,
        remaining: count,
        continuation,
    };
}
const fn complete_phrase(position: &mut TrackPosition) -> Option<Pass> {
    let TrackPosition::Repeated {
        remaining,
        cursor,
        continuation,
        ..
    } = position
    else {
        return Some(Pass::RootCompleted);
    };
    if let Some(left) = count_down(*remaining) {
        *remaining = left;
        *cursor = 0;
    } else {
        *position = TrackPosition::Root {
            cursor: *continuation,
        };
    }
    None
}
fn apply(track: &mut TrackState, mix: &mut SongMix, event: &MusicEvent) {
    match event {
        MusicEvent::Timing {
            duration,
            articulation,
        } => {
            track.duration = *duration;
            if let Some(choice) = articulation {
                track.articulation = choice.ratio;
                track.strength = choice.strength;
            }
        }
        MusicEvent::Tone(pitch) => track.pitch = *pitch,
        MusicEvent::Loudness(value) => track.loudness = Loudness(fractional(*value)),
        MusicEvent::Ramp { turns, target } => {
            track.ramp = Some(ramp_from(track.loudness, *turns, *target));
        }
        MusicEvent::Timbre(timbre) => track.timbre = *timbre,
        MusicEvent::Offset(offset) => track.offset = *offset,
        MusicEvent::MasterLoudness(value) => mix.master = Loudness(fractional(*value)),
        MusicEvent::Percussion(set) => mix.percussion = *set,
        MusicEvent::EchoMix {
            voices,
            left,
            right,
        } => {
            mix.echo_voices.clone_from(voices);
            mix.echo_left = fractional(*left);
            mix.echo_right = fractional(*right);
            mix.echo_enabled = crate::audio::EchoWrites::Enabled;
        }
        MusicEvent::EchoSpace {
            delay,
            feedback,
            filter,
        } => {
            mix.echo_delay = *delay;
            mix.feedback = *feedback;
            mix.filter = *filter;
        }
        MusicEvent::Sustain | MusicEvent::Repeat { .. } | MusicEvent::Complete => {}
    }
}
pub(crate) fn fractional(whole: u8) -> u16 {
    u16::from(whole).saturating_mul(FRACTIONS)
}
#[must_use]
pub fn ramp_from(loudness: Loudness, turns: NonZeroU8, target: u8) -> LoudnessRamp {
    let [whole, _] = loudness.0.to_be_bytes();
    let step = i32::from(target)
        .saturating_sub(i32::from(whole))
        .saturating_mul(i32::from(FRACTIONS))
        .checked_div(i32::from(turns.get()))
        .unwrap_or(0);
    let [low, high, ..] = step.to_le_bytes();
    LoudnessRamp {
        remaining: turns,
        target,
        increment: i16::from_le_bytes([low, high]),
    }
}
fn advance_ramp(track: &mut TrackState) {
    let Some(ramp) = track.ramp.as_mut() else {
        return;
    };
    if let Some(left) = count_down(ramp.remaining) {
        ramp.remaining = left;
        track.loudness = Loudness(track.loudness.0.wrapping_add_signed(ramp.increment));
    } else {
        track.loudness = Loudness(fractional(ramp.target));
        track.ramp = None;
    }
}

#[cfg(test)]
mod tests;
