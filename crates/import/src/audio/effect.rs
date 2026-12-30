use std::collections::{BTreeMap, HashSet};
use std::num::NonZeroU8;
use std::ops::Range;

use data::assets::audio::{
    CueAlias, CueAliases, CueId, EffectClip, EffectPartContent, EffectPitch, EffectSpan,
    EffectTurns, PitchMotion, SoundGroup, cue_name,
};

use super::DecodedEffects;
use super::offers::native_alias;
use super::source::{Reader, Region, Resources, Upload};
use crate::reader::{Refused, Why};

#[derive(Clone, Copy)]
struct ClipSource {
    alias: CueAlias,
    parts: usize,
}

struct OpeningClip {
    cue: CueId,
    parts: usize,
}

impl OpeningClip {
    const fn new(cue: CueId, parts: usize) -> Self {
        Self { cue, parts }
    }
}

const OPENING_CLIPS: [OpeningClip; 8] = [
    OpeningClip::new(CueId::Footstep, 1),
    OpeningClip::new(CueId::PlainSpin, 1),
    OpeningClip::new(CueId::SpinEnded, 1),
    OpeningClip::new(CueId::Land, 2),
    OpeningClip::new(CueId::Beam, 1),
    OpeningClip::new(CueId::SamusSilence, 1),
    OpeningClip::new(CueId::BackgroundSilence, 1),
    OpeningClip::new(CueId::Door, 2),
];

struct Library {
    range: Range<usize>,
    directory_end: usize,
}

struct ShelvedClip {
    library: Library,
    definition: ClipSource,
}

const fn library(group: SoundGroup) -> Library {
    match group {
        SoundGroup::Action => Library {
            range: 0x2aed..0x3154,
            directory_end: 0x2b71,
        },
        SoundGroup::Ambient => Library {
            range: 0x39b3..0x4703,
            directory_end: 0x3ab1,
        },
        SoundGroup::Contact => Library {
            range: 0x4e8f..0x530e,
            directory_end: 0x4eed,
        },
    }
}

pub(super) fn decode(
    common: &Upload<'_>,
    area: &Upload<'_>,
    resources: &mut Resources<'_>,
) -> Result<DecodedEffects, Refused> {
    let mut decoding = Decoding::default();
    for OpeningClip { cue, parts } in OPENING_CLIPS {
        let name = cue_name(cue);
        let in_cue = |error: Refused| error.in_record(&format!("sound cue {name}"));
        let definition = decoding.alias(cue, parts).map_err(in_cue)?;
        let library = cue_library(area, definition.alias.group).map_err(in_cue)?;
        let clip = clip(
            common,
            ShelvedClip {
                library,
                definition,
            },
            resources,
            &mut decoding.used,
        )
        .map_err(in_cue)?;
        let _ = decoding.clips.insert(cue, clip);
    }
    Ok(DecodedEffects {
        clips: decoding.clips,
        aliases: decoding.aliases,
    })
}

#[derive(Default)]
struct Decoding {
    clips: BTreeMap<CueId, EffectClip>,
    aliases: CueAliases,
    used: UsedRanges,
    ports: HashSet<CueAlias>,
}

#[derive(Debug, Default, PartialEq, Eq)]
struct UsedRanges(Vec<Range<usize>>);

impl UsedRanges {
    fn claim(&mut self, range: Range<usize>) -> Result<(), Refused> {
        if self
            .0
            .iter()
            .any(|old| range.start < old.end && old.start < range.end)
        {
            Err(cue_fault())
        } else {
            self.0.push(range);
            Ok(())
        }
    }
}

impl Decoding {
    fn alias(&mut self, cue: CueId, parts: usize) -> Result<ClipSource, Refused> {
        let alias = native_alias(cue);
        if !self.ports.insert(alias)
            || self
                .aliases
                .insert(cue_name(cue).to_owned(), alias)
                .is_some()
        {
            Err(cue_fault())
        } else {
            Ok(ClipSource { alias, parts })
        }
    }
}

fn cue_library(area: &Upload<'_>, group: SoundGroup) -> Result<Library, Refused> {
    let library = library(group);
    if area.has_block_overlap(&library.range) {
        Err(cue_fault())
    } else {
        Ok(library)
    }
}

fn clip(
    common: &Upload<'_>,
    shelved: ShelvedClip,
    resources: &mut Resources<'_>,
    used: &mut UsedRanges,
) -> Result<EffectClip, Refused> {
    let ShelvedClip {
        library: Library {
            range,
            directory_end,
        },
        definition,
    } = shelved;
    let region = common.slice(range)?;
    let index = usize::from(definition.alias.byte.checked_sub(1).ok_or_else(cue_fault)?);
    let entry = region.start.saturating_add(index.saturating_mul(2));
    let directory = region.slice(region.start..directory_end)?;
    let list = directory.offset(entry)?;
    let payload = region.slice(directory_end..region.end())?;
    let head = list.saturating_add(definition.parts.saturating_mul(2));
    let roots = (0..definition.parts)
        .map(|part| payload.offset(list.saturating_add(part.saturating_mul(2))))
        .collect::<Result<Vec<usize>, Refused>>()?;
    check_roots(&roots, head)?;
    let ClipParts { end, parts } = read_parts(payload, &roots, head, resources)?;
    used.claim(list..end)?;
    Ok(EffectClip { parts })
}

fn check_roots(roots: &[usize], head: usize) -> Result<(), Refused> {
    if roots.first() != Some(&head)
        || roots
            .windows(2)
            .any(|pair| matches!(pair, [first, second] if first >= second))
    {
        Err(cue_fault())
    } else {
        Ok(())
    }
}

fn read_parts(
    payload: Region<'_>,
    roots: &[usize],
    head: usize,
    resources: &mut Resources<'_>,
) -> Result<ClipParts, Refused> {
    let payload_end = payload.end();
    let mut read = ClipParts {
        end: head,
        parts: Vec::new(),
    };
    for (position, &root) in roots.iter().enumerate() {
        read.add(
            payload,
            part_source(roots, payload_end, position, root),
            resources,
        )?;
    }
    Ok(read)
}

struct PartSource {
    root: usize,
    limit: usize,
}

struct ClipParts {
    end: usize,
    parts: Vec<EffectPartContent>,
}

fn part_source(roots: &[usize], payload_end: usize, position: usize, root: usize) -> PartSource {
    let limit = roots.get(position.saturating_add(1)).copied();
    PartSource {
        root,
        limit: limit.unwrap_or(payload_end),
    }
}

impl ClipParts {
    fn add(
        &mut self,
        payload: Region<'_>,
        PartSource { root, limit }: PartSource,
        resources: &mut Resources<'_>,
    ) -> Result<(), Refused> {
        if root == self.end {
            Ok(())
        } else {
            Err(cue_fault())
        }?;
        let DecodedPart { content, end } = part(
            Reader {
                region: payload.slice(root..limit)?,
                at: root,
            },
            resources,
        )?;
        self.end = end;
        self.parts.push(content);
        Ok(())
    }
}

struct DecodedPart {
    content: EffectPartContent,
    end: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PartEnd {
    Reading,
    Ended { loop_start: Option<usize> },
}

struct PartWalk {
    spans: Vec<EffectSpan>,
    loop_point: Option<usize>,
    motion: Option<PitchMotion>,
    end: PartEnd,
}

impl PartWalk {
    fn turn(
        &mut self,
        reader: &mut Reader<'_>,
        resources: &mut Resources<'_>,
    ) -> Option<Result<(), Refused>> {
        match self.end {
            PartEnd::Reading => Some(self.opcode(reader, resources)),
            PartEnd::Ended { .. } => None,
        }
    }

    fn opcode(
        &mut self,
        reader: &mut Reader<'_>,
        resources: &mut Resources<'_>,
    ) -> Result<(), Refused> {
        let [opcode] = reader.take()?;
        match opcode {
            0xff => self.stop(),
            0xfb => {
                self.end = PartEnd::Ended {
                    loop_start: Some(self.loop_point.unwrap_or(0)),
                };
                Ok(())
            }
            0xfe => self.mark_loop(reader),
            0xf5 => self.slide(reader),
            0..=0xf4 => {
                let span = span(reader, resources, opcode, self.motion.clone())?;
                self.spans.push(span);
                Ok(())
            }
            _ => Err(effect_fault()),
        }
    }

    fn stop(&mut self) -> Result<(), Refused> {
        match self.loop_point {
            None => {
                self.end = PartEnd::Ended { loop_start: None };
                Ok(())
            }
            Some(_) => Err(effect_fault()),
        }
    }

    fn mark_loop(&mut self, reader: &mut Reader<'_>) -> Result<(), Refused> {
        let None = self.loop_point else {
            return Err(effect_fault());
        };
        if reader.take::<1>()? == [0] {
            self.loop_point = Some(self.spans.len());
            Ok(())
        } else {
            Err(effect_fault())
        }
    }

    fn slide(&mut self, reader: &mut Reader<'_>) -> Result<(), Refused> {
        match (&self.motion, self.spans.len()) {
            (None, 0) => {
                let [speed, target] = reader.take()?;
                self.motion = Some(PitchMotion {
                    speed: NonZeroU8::new(speed).ok_or_else(effect_fault)?,
                    target: pitch(target)?,
                });
                Ok(())
            }
            _ => Err(effect_fault()),
        }
    }

    fn finish(self, at: usize) -> Result<DecodedPart, Refused> {
        let PartEnd::Ended { loop_start } = self.end else {
            return Err(effect_fault());
        };
        if self.spans.is_empty() || matches!(loop_start, Some(index) if index >= self.spans.len()) {
            Err(effect_fault())
        } else {
            Ok(DecodedPart {
                content: EffectPartContent {
                    spans: self.spans,
                    loop_start,
                },
                end: at,
            })
        }
    }
}

fn part(mut reader: Reader<'_>, resources: &mut Resources<'_>) -> Result<DecodedPart, Refused> {
    let mut walk = PartWalk {
        spans: Vec::new(),
        loop_point: None,
        motion: None,
        end: PartEnd::Reading,
    };
    std::iter::repeat(())
        .scan(&mut walk, |state, ()| state.turn(&mut reader, resources))
        .collect::<Result<(), Refused>>()?;
    walk.finish(reader.at)
}

fn span(
    reader: &mut Reader<'_>,
    resources: &mut Resources<'_>,
    instrument: u8,
    motion: Option<PitchMotion>,
) -> Result<EffectSpan, Refused> {
    let [_, _, note, duration] = reader.take()?;
    let pitch = pitch(note)?;
    if matches!(motion.as_ref(), Some(slide) if slide.target.get() <= pitch.get()) {
        Err(effect_fault())
    } else {
        Ok(EffectSpan {
            duration: EffectTurns(NonZeroU8::new(duration).ok_or_else(effect_fault)?),
            pitch,
            timbre: resources.instrument(instrument)?,
            motion,
        })
    }
}

fn pitch(value: u8) -> Result<EffectPitch, Refused> {
    EffectPitch::new(value & 0x7f).ok_or_else(effect_fault)
}

#[cfg(test)]
mod tests;

fn cue_fault() -> Refused {
    Refused::new("definition", Why::Layout)
}

fn effect_fault() -> Refused {
    Refused::new("effect span", Why::Unknown)
}
