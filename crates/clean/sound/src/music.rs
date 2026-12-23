use crate::audio::{
    Articulation, Loudness, LoudnessRamp, MusicEvent, MusicTurns, SongMix, SongState, TrackContent,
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
        if track.state.progress(track.graph, mix) == Pass::RootCompleted {
            restart(tracks, mix);
            break;
        }
    }
    for track in tracks {
        track.state.advance_ramp();
    }
}

fn restart(tracks: &mut [AdmittedTrack<'_>], mix: &mut SongMix) {
    for AdmittedTrack { state, graph } in tracks {
        state.restart(graph, mix);
    }
}

fn consume(track: &mut TrackState, graph: &TrackContent, mix: &mut SongMix) -> Pass {
    while let Some(event) = event_at(graph, &track.position) {
        if let Some(end) = track.take(mix, event) {
            return end;
        }
    }
    Pass::RootCompleted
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

#[cfg(test)]
mod tests;

impl TrackState {
    fn restart(&mut self, graph: &TrackContent, mix: &mut SongMix) {
        self.position = TrackPosition::Root { cursor: 0 };
        self.ramp = None;
        let _ = consume(self, graph, mix);
    }

    fn progress(&mut self, graph: &TrackContent, mix: &mut SongMix) -> Pass {
        let Some(left) = count_down(self.note.0) else {
            return consume(self, graph, mix);
        };
        self.note = MusicTurns(left);
        self.release = self.release.saturating_sub(1);
        Pass::Sounding
    }

    fn take(&mut self, mix: &mut SongMix, event: &MusicEvent) -> Option<Pass> {
        match event {
            MusicEvent::Repeat { phrase, count } => {
                enter_phrase(&mut self.position, *phrase, *count);
                None
            }
            MusicEvent::Complete => complete_phrase(&mut self.position),
            MusicEvent::Tone(_) | MusicEvent::Sustain => {
                self.apply(mix, event);
                next_event(&mut self.position);
                self.start_note();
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
                self.apply(mix, event);
                next_event(&mut self.position);
                None
            }
        }
    }

    fn start_note(&mut self) {
        self.note = self.duration;
        let scaled = u16::from(self.duration.0.get()).saturating_mul(u16::from(self.articulation));
        let [release, _] = scaled.to_be_bytes();
        self.release = release.max(1);
    }

    const fn set_timing(&mut self, duration: MusicTurns, articulation: Option<&Articulation>) {
        self.duration = duration;
        if let Some(choice) = articulation {
            self.articulation = choice.ratio;
            self.strength = choice.strength;
        }
    }

    fn apply(&mut self, mix: &mut SongMix, event: &MusicEvent) {
        match event {
            MusicEvent::Timing {
                duration,
                articulation,
            } => self.set_timing(*duration, articulation.as_ref()),
            MusicEvent::Tone(pitch) => self.pitch = *pitch,
            MusicEvent::Loudness(value) => self.loudness = Loudness(fractional(*value)),
            MusicEvent::Ramp { turns, target } => {
                self.ramp = Some(ramp_from(self.loudness, *turns, *target));
            }
            MusicEvent::Timbre(timbre) => self.timbre = *timbre,
            MusicEvent::Offset(offset) => self.offset = *offset,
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

    fn advance_ramp(&mut self) {
        let Some(ramp) = self.ramp.as_mut() else {
            return;
        };
        if let Some(left) = count_down(ramp.remaining) {
            ramp.remaining = left;
            self.loudness = Loudness(self.loudness.0.wrapping_add_signed(ramp.increment));
        } else {
            self.loudness = Loudness(fractional(ramp.target));
            self.ramp = None;
        }
    }
}
