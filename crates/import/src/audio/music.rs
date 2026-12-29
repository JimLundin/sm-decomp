use data::assets::audio::{
    Articulation, EffectVoiceId, MusicEvent, MusicTurns, MusicalPitch, PitchOffset, TrackContent,
    VoiceId,
};
use std::num::NonZeroU8;
use std::ops::ControlFlow;
use std::ops::Range;

use super::DecodedMusic;
use super::source::{Reader, Region, Resources, Upload};
use crate::reader::{Refused, Why};

const ARTICULATION: usize = 0x5800;
const FIRST_AREA_TRACK: u8 = 5;
const AREA_TRACKS: usize = 0x5828;
const AREA_DIRECTORY_END: usize = 0x5830;
const VOICES: [VoiceId; 8] = [
    VoiceId::FirstMusic,
    VoiceId::SecondMusic,
    VoiceId::Effect(EffectVoiceId::V2),
    VoiceId::Effect(EffectVoiceId::V3),
    VoiceId::Effect(EffectVoiceId::V4),
    VoiceId::Effect(EffectVoiceId::V5),
    VoiceId::Effect(EffectVoiceId::V6),
    VoiceId::Effect(EffectVoiceId::V7),
];

pub(super) fn decode(
    area: &Upload<'_>,
    track: u8,
    resources: &mut Resources<'_, '_>,
) -> Result<DecodedMusic, Refused> {
    let song = area.block(AREA_TRACKS)?;
    let tables = area.slice(ARTICULATION..ARTICULATION.saturating_add(24))?;
    let slot = usize::from(
        track
            .checked_sub(FIRST_AREA_TRACK)
            .ok_or_else(arrangement_fault)?,
    );
    let directory = song.slice(AREA_TRACKS..AREA_DIRECTORY_END)?;
    let arrangement = directory.offset(AREA_TRACKS.saturating_add(slot.saturating_mul(2)))?;
    let voices = read_voices(song, arrangement)?;
    let mut decoder = Tracks {
        song: song.slice(voices.events..song.end())?,
        tables,
        echo_delay: None,
        used: Vec::new(),
    };
    let tracks = voices
        .roots
        .into_iter()
        .map(|root| decoder.track(root, resources))
        .collect::<Result<Vec<TrackContent>, Refused>>()?;
    Ok(DecodedMusic {
        tracks,
        echo_delay: decoder.echo_delay.ok_or_else(track_fault)?,
    })
}

struct Voices {
    roots: [usize; 2],
    events: usize,
}

fn read_voices(song: Region<'_>, arrangement: usize) -> Result<Voices, Refused> {
    let mut reader = Reader {
        region: song.slice(AREA_DIRECTORY_END..song.end())?,
        at: arrangement,
    };
    let [
        table_lo,
        table_hi,
        repeat,
        high,
        target_lo,
        target_hi,
        end_lo,
        end_hi,
    ] = reader.take()?;
    let word = |lo, hi| usize::from(u16::from_le_bytes([lo, hi]));
    if [repeat, high, end_lo, end_hi] != [0xff, 0, 0, 0]
        || word(target_lo, target_hi) != arrangement
    {
        Err(arrangement_fault())
    } else {
        Ok(())
    }?;
    let table = word(table_lo, table_hi);
    if table < reader.at {
        Err(arrangement_fault())
    } else {
        Ok(())
    }?;
    let [a_lo, a_hi, b_lo, b_hi, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0] = song.get(table)? else {
        return Err(arrangement_fault());
    };
    Ok(Voices {
        roots: [word(a_lo, a_hi), word(b_lo, b_hi)],
        events: table.saturating_add(16),
    })
}

struct Tracks<'rom> {
    song: Region<'rom>,
    tables: Region<'rom>,
    echo_delay: Option<u8>,
    used: Vec<Range<usize>>,
}

impl<'rom> Tracks<'rom> {
    fn track(
        &mut self,
        root: usize,
        resources: &mut Resources<'_, '_>,
    ) -> Result<TrackContent, Refused> {
        let mut calls = PhraseCalls {
            start: root,
            targets: Vec::new(),
        };
        let first = self.phrase(root, Some(&mut calls), resources)?;
        let phrases = core::iter::once(Ok(first))
            .chain(
                calls
                    .targets
                    .into_iter()
                    .map(|target| self.phrase(target, None, resources)),
            )
            .collect::<Result<Vec<Vec<MusicEvent>>, Refused>>()?;
        Ok(TrackContent { phrases })
    }

    fn phrase(
        &mut self,
        start: usize,
        calls: Option<&mut PhraseCalls>,
        resources: &mut Resources<'_, '_>,
    ) -> Result<Vec<MusicEvent>, Refused> {
        let opening = PhraseRead {
            reader: Reader {
                region: self.song,
                at: start,
            },
            events: Vec::new(),
            stretch: PhraseStretch::UntilSound,
        };
        let sounded = self.events_through(opening, None, resources)?;
        if sounded.events.last() == Some(&MusicEvent::Complete) {
            Err(track_fault())
        } else {
            Ok(())
        }?;
        let PhraseRead { reader, events, .. } = self.events_through(
            PhraseRead {
                stretch: PhraseStretch::UntilComplete,
                ..sounded
            },
            calls,
            resources,
        )?;
        if self
            .used
            .iter()
            .any(|old| start < old.end && old.start < reader.at)
        {
            Err(track_fault())
        } else {
            self.used.push(start..reader.at);
            Ok(events)
        }
    }

    fn events_through(
        &mut self,
        from: PhraseRead<'rom>,
        mut calls: Option<&mut PhraseCalls>,
        resources: &mut Resources<'_, '_>,
    ) -> Result<PhraseRead<'rom>, Refused> {
        let flow = core::iter::repeat(())
            .try_fold(from, |read, ()| self.read_one(read, &mut calls, resources));
        match flow {
            ControlFlow::Break(outcome) => outcome,
            ControlFlow::Continue(read) => Ok(read),
        }
    }

    fn read_one(
        &mut self,
        mut read: PhraseRead<'rom>,
        calls: &mut Option<&mut PhraseCalls>,
        resources: &mut Resources<'_, '_>,
    ) -> ControlFlow<Result<PhraseRead<'rom>, Refused>, PhraseRead<'rom>> {
        match self.timed_event(&mut read, calls.as_deref_mut(), resources) {
            Ok(event) => read.extended(event).map_break(Ok),
            Err(fault) => ControlFlow::Break(Err(fault)),
        }
    }

    fn timed_event(
        &mut self,
        read: &mut PhraseRead<'rom>,
        calls: Option<&mut PhraseCalls>,
        resources: &mut Resources<'_, '_>,
    ) -> Result<MusicEvent, Refused> {
        let event = self.event(&mut read.reader, calls, resources)?;
        check_timing(read.events.last(), &event)?;
        Ok(event)
    }

    fn event(
        &mut self,
        reader: &mut Reader<'_>,
        calls: Option<&mut PhraseCalls>,
        resources: &mut Resources<'_, '_>,
    ) -> Result<MusicEvent, Refused> {
        let [opcode] = reader.take()?;
        match opcode {
            0 => Ok(MusicEvent::Complete),
            1..=0x7f => self.timing(opcode, reader),
            0x80..=0xc7 => Ok(MusicEvent::Tone(
                MusicalPitch::new(opcode & 0x7f).ok_or_else(track_fault)?,
            )),
            0xc8 => Ok(MusicEvent::Sustain),
            0xef => repeat(reader, calls),
            _ => self.control(opcode, reader, resources),
        }
    }

    fn timing(&self, opcode: u8, reader: &mut Reader<'_>) -> Result<MusicEvent, Refused> {
        let [next] = reader.region.get(reader.at)?;
        let articulation = if next < 0x80 {
            let _ = reader.take::<1>()?;
            let [ratio] = self
                .tables
                .get(ARTICULATION.saturating_add(usize::from(next >> 4)))?;
            let [strength] = self.tables.get(
                ARTICULATION
                    .saturating_add(8)
                    .saturating_add(usize::from(next & 0xf)),
            )?;
            Some(Articulation { ratio, strength })
        } else {
            None
        };
        Ok(MusicEvent::Timing {
            duration: MusicTurns(NonZeroU8::new(opcode).ok_or_else(track_fault)?),
            articulation,
        })
    }

    fn control(
        &mut self,
        opcode: u8,
        reader: &mut Reader<'_>,
        resources: &mut Resources<'_, '_>,
    ) -> Result<MusicEvent, Refused> {
        match opcode {
            0xe0 => {
                let [instrument] = reader.take()?;
                let number = NonZeroU8::new(instrument).ok_or_else(track_fault)?;
                Ok(MusicEvent::Timbre(resources.instrument(number.get())?))
            }
            0xe5 => {
                let [value] = reader.take()?;
                Ok(MusicEvent::MasterLoudness(value))
            }
            0xed => {
                let [value] = reader.take()?;
                Ok(MusicEvent::Loudness(value))
            }
            0xee => {
                let [turns, target] = reader.take()?;
                Ok(MusicEvent::Ramp {
                    turns: NonZeroU8::new(turns).ok_or_else(track_fault)?,
                    target,
                })
            }
            0xf4 => zero_offset(reader),
            0xf5 => echo_mix(reader),
            0xf7 => self.echo_space(reader),
            0xfa => {
                let [percussion] = reader.take()?;
                Ok(MusicEvent::Percussion(u16::from(percussion)))
            }
            _ => Err(track_fault()),
        }
    }

    fn echo_space(&mut self, reader: &mut Reader<'_>) -> Result<MusicEvent, Refused> {
        let [delay, feedback, filter] = reader.take()?;
        if delay > 15
            || feedback > 127
            || filter != 0
            || self.echo_delay.get_or_insert(delay) != &delay
        {
            Err(track_fault())
        } else {
            Ok(MusicEvent::EchoSpace {
                delay,
                feedback,
                filter: u16::from(filter),
            })
        }
    }
}

struct PhraseCalls {
    start: usize,
    targets: Vec<usize>,
}

struct PhraseRead<'rom> {
    reader: Reader<'rom>,
    events: Vec<MusicEvent>,
    stretch: PhraseStretch,
}

#[derive(Clone, Copy)]
enum PhraseStretch {
    UntilSound,
    UntilComplete,
}

impl PhraseRead<'_> {
    fn extended(self, event: MusicEvent) -> ControlFlow<Self, Self> {
        match (self.stretch, &event) {
            (
                PhraseStretch::UntilSound,
                MusicEvent::Tone(_) | MusicEvent::Sustain | MusicEvent::Complete,
            )
            | (PhraseStretch::UntilComplete, MusicEvent::Complete) => {
                ControlFlow::Break(self.with(event))
            }
            _ => ControlFlow::Continue(self.with(event)),
        }
    }

    fn with(mut self, event: MusicEvent) -> Self {
        self.events.push(event);
        self
    }
}

fn zero_offset(reader: &mut Reader<'_>) -> Result<MusicEvent, Refused> {
    match reader.take()? {
        [0] => Ok(MusicEvent::Offset(PitchOffset::Zero)),
        _ => Err(track_fault()),
    }
}

fn check_timing(last: Option<&MusicEvent>, event: &MusicEvent) -> Result<(), Refused> {
    match (last, event) {
        (_, MusicEvent::Tone(_) | MusicEvent::Sustain) => Ok(()),
        (Some(MusicEvent::Timing { .. }), _) => Err(track_fault()),
        _ => Ok(()),
    }
}

fn repeat(reader: &mut Reader<'_>, calls: Option<&mut PhraseCalls>) -> Result<MusicEvent, Refused> {
    let [lo, hi, count] = reader.take()?;
    let target = usize::from(u16::from_le_bytes([lo, hi]));
    let available = calls.ok_or_else(track_fault)?;
    if target == available.start {
        Err(track_fault())
    } else {
        let targets = &mut available.targets;
        let index = match targets.iter().position(|&previous| previous == target) {
            Some(index) => index,
            None => {
                let index = targets.len();
                targets.push(target);
                index
            }
        };
        Ok(MusicEvent::Repeat {
            phrase: index.saturating_add(1),
            count: NonZeroU8::new(count).ok_or_else(track_fault)?,
        })
    }
}

fn echo_mix(reader: &mut Reader<'_>) -> Result<MusicEvent, Refused> {
    let [members, left, right] = reader.take()?;
    if (left | right) & 0x80 != 0 {
        Err(track_fault())
    } else {
        let voices = VOICES
            .into_iter()
            .enumerate()
            .filter(|&(bit, _)| members & (1 << bit) != 0)
            .map(|(_, voice)| voice)
            .collect();
        Ok(MusicEvent::EchoMix {
            voices,
            left,
            right,
        })
    }
}

#[cfg(test)]
mod tests;

fn arrangement_fault() -> Refused {
    Refused::new("Ceres music arrangement", Why::Layout)
}

fn track_fault() -> Refused {
    Refused::new("Ceres music track", Why::Unknown)
}
