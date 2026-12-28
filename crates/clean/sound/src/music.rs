use crate::audio::{
    Articulation, EchoWrites, Loudness, LoudnessRamp, MusicEvent, MusicTurns, SongMix, SongState,
    TrackContent, TrackPosition, TrackState, VoiceId, count_down,
};
use std::collections::BTreeSet;
use std::num::NonZeroU8;
use types::bounded::add_words;
const FRACTIONS: u16 = 256;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pass {
    Sounding,
    RootCompleted,
}
#[derive(Clone, Debug)]
pub(crate) struct AdmittedTrack {
    pub(crate) state: TrackState,
    pub(crate) graph: TrackContent,
}

#[derive(Clone, Debug)]
pub(crate) struct AdmittedSong {
    pub(crate) tracks: Vec<AdmittedTrack>,
    pub(crate) mix: SongMix,
}

impl From<AdmittedSong> for SongState {
    fn from(song: AdmittedSong) -> Self {
        Self {
            tracks: song.tracks.into_iter().map(|track| track.state).collect(),
            mix: song.mix,
        }
    }
}

pub(crate) fn turn(song: &mut AdmittedSong) {
    let AdmittedSong { tracks, mix } = song;
    if tracks
        .iter_mut()
        .any(|track| track.state.progress(&track.graph, mix) == Pass::RootCompleted)
    {
        restart(tracks, mix);
    }
    for track in tracks {
        track.state.advance_ramp();
    }
}

fn restart(tracks: &mut [AdmittedTrack], mix: &mut SongMix) {
    for AdmittedTrack { state, graph } in tracks {
        state.restart(graph, mix);
    }
}

fn consume(track: &mut TrackState, graph: &TrackContent, mix: &mut SongMix) -> Pass {
    match graph.event_at(&track.position) {
        Some(event) => match track.take(mix, event) {
            Some(end) => end,
            None => consume(track, graph, mix),
        },
        None => Pass::RootCompleted,
    }
}

impl TrackPosition {
    const fn advanced(&self) -> Self {
        match *self {
            Self::Root { cursor } => Self::Root {
                cursor: cursor.saturating_add(1),
            },
            Self::Repeated {
                phrase,
                cursor,
                remaining,
                continuation,
            } => Self::Repeated {
                phrase,
                cursor: cursor.saturating_add(1),
                remaining,
                continuation,
            },
        }
    }

    const fn phrase(&self, phrase: usize, count: NonZeroU8) -> Self {
        let continuation = match self {
            Self::Root { cursor } | Self::Repeated { cursor, .. } => cursor.saturating_add(1),
        };
        Self::Repeated {
            phrase,
            cursor: 0,
            remaining: count,
            continuation,
        }
    }

    const fn after_phrase(&self) -> Option<Self> {
        match self {
            Self::Root { .. } => None,
            &Self::Repeated {
                phrase,
                remaining,
                continuation,
                ..
            } => Some(match count_down(remaining) {
                Some(left) => Self::Repeated {
                    phrase,
                    cursor: 0,
                    remaining: left,
                    continuation,
                },
                None => Self::Root {
                    cursor: continuation,
                },
            }),
        }
    }
}

pub(crate) fn fractional(whole: u8) -> u16 {
    u16::from(whole).saturating_mul(FRACTIONS)
}
#[must_use]
pub fn ramp_from(Loudness(loudness): Loudness, turns: NonZeroU8, target: u8) -> LoudnessRamp {
    let [whole, _] = loudness.to_be_bytes();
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
        let MusicTurns(note) = self.note;
        match count_down(note) {
            Some(left) => {
                self.note = MusicTurns(left);
                self.release = self.release.saturating_sub(1);
                Pass::Sounding
            }
            None => consume(self, graph, mix),
        }
    }

    fn take(&mut self, mix: &mut SongMix, event: &MusicEvent) -> Option<Pass> {
        match event {
            &MusicEvent::Repeat { phrase, count } => {
                self.position = self.position.phrase(phrase, count);
                None
            }
            MusicEvent::Complete => match self.position.after_phrase() {
                Some(position) => {
                    self.position = position;
                    None
                }
                None => Some(Pass::RootCompleted),
            },
            MusicEvent::Tone(_) | MusicEvent::Sustain => {
                self.apply(mix, event);
                self.position = self.position.advanced();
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
                self.position = self.position.advanced();
                None
            }
        }
    }

    fn start_note(&mut self) {
        self.note = self.duration;
        let MusicTurns(duration) = self.duration;
        let scaled = u16::from(duration.get()).saturating_mul(u16::from(self.articulation));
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
            } => self.set_timing(duration.to_owned(), articulation.as_ref()),

            &MusicEvent::Tone(pitch) => self.pitch = pitch,
            &MusicEvent::Loudness(value) => self.loudness = Loudness(fractional(value)),
            &MusicEvent::Ramp { turns, target } => {
                self.ramp = Some(ramp_from(self.loudness, turns, target));
            }
            &MusicEvent::Timbre(timbre) => self.timbre = timbre,
            &MusicEvent::Offset(offset) => self.offset = offset,
            &MusicEvent::MasterLoudness(value) => mix.set_master(Loudness(fractional(value))),
            &MusicEvent::Percussion(set) => mix.choose_percussion(set),
            MusicEvent::EchoMix {
                voices,
                left,
                right,
            } => mix.set_echo_mix(
                voices,
                EchoLevels {
                    left: left.to_owned(),
                    right: right.to_owned(),
                },
            ),

            &MusicEvent::EchoSpace {
                delay,
                feedback,
                filter,
            } => {
                mix.set_echo_space(EchoSpace {
                    delay,
                    feedback,
                    filter,
                });
            }
            MusicEvent::Sustain | MusicEvent::Repeat { .. } | MusicEvent::Complete => {}
        }
    }

    fn advance_ramp(&mut self) {
        if let Some(ramp) = &self.ramp {
            let RampTurn {
                loudness,
                next_ramp,
            } = ramp.advanced(self.loudness);
            self.loudness = loudness;
            self.ramp = next_ramp;
        }
    }
}

struct RampTurn {
    loudness: Loudness,
    next_ramp: Option<LoudnessRamp>,
}

impl LoudnessRamp {
    fn advanced(&self, Loudness(current): Loudness) -> RampTurn {
        match count_down(self.remaining) {
            Some(remaining) => RampTurn {
                loudness: Loudness(
                    add_words(current, self.increment.cast_unsigned())
                        .value
                        .get(),
                ),
                next_ramp: Some(Self {
                    remaining,
                    target: self.target,
                    increment: self.increment,
                }),
            },
            None => RampTurn {
                loudness: Loudness(fractional(self.target)),
                next_ramp: None,
            },
        }
    }
}

struct EchoLevels {
    left: u8,
    right: u8,
}

struct EchoSpace {
    delay: u8,
    feedback: u8,
    filter: u16,
}

impl SongMix {
    const fn set_master(&mut self, master: Loudness) {
        self.master = master;
    }

    const fn choose_percussion(&mut self, set: u16) {
        self.percussion = set;
    }

    fn set_echo_mix(&mut self, voices: &BTreeSet<VoiceId>, EchoLevels { left, right }: EchoLevels) {
        self.echo_voices.clone_from(voices);
        self.echo_left = fractional(left);
        self.echo_right = fractional(right);
        self.echo_enabled = EchoWrites::Enabled;
    }

    const fn set_echo_space(
        &mut self,
        EchoSpace {
            delay,
            feedback,
            filter,
        }: EchoSpace,
    ) {
        self.echo_delay = delay;
        self.feedback = feedback;
        self.filter = filter;
    }
}
