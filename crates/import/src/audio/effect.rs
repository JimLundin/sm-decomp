use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU8;
use std::ops::Range;

use data::assets::audio::{
    CueAlias, CueAliases, CueId, EffectClip, EffectPartContent, EffectPitch, EffectSpan,
    EffectTurns, PitchMotion, SoundGroup, cue_name,
};

use super::source::{Reader, Region, Resources, Upload};
use crate::reader::{Refused, Why};

#[derive(Clone, Copy)]
struct CueSource {
    cue: CueId,
    alias: CueAlias,
    parts: usize,
}

const CUES: [CueSource; 8] = [
    cue(SoundGroup::Contact, 6, CueId::Footstep, 1),
    cue(SoundGroup::Action, 49, CueId::Spin, 1),
    cue(SoundGroup::Action, 50, CueId::EndSpin, 1),
    cue(SoundGroup::Contact, 5, CueId::Land, 2),
    cue(SoundGroup::Action, 11, CueId::Beam, 1),
    cue(SoundGroup::Action, 2, CueId::SamusSilence, 1),
    cue(SoundGroup::Ambient, 113, CueId::BackgroundSilence, 1),
    cue(SoundGroup::Contact, 44, CueId::Door, 2),
];

const fn cue(group: SoundGroup, byte: u8, cue: CueId, parts: usize) -> CueSource {
    CueSource {
        cue,
        alias: CueAlias { group, byte },
        parts,
    }
}

struct Library {
    range: Range<usize>,
    directory_end: usize,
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
    resources: &mut Resources<'_, '_>,
) -> Result<(BTreeMap<CueId, EffectClip>, CueAliases), Refused> {
    let mut clips = BTreeMap::new();
    let mut aliases = CueAliases::new();
    let mut used = Vec::new();
    let mut ports = BTreeSet::new();
    for definition in CUES {
        let alias = definition.alias;
        let name = cue_name(definition.cue);
        let in_cue = |error: Refused| error.in_record(&format!("sound cue {name}"));
        if !ports.insert((alias.group, alias.byte))
            || aliases.insert(name.to_owned(), alias).is_some()
        {
            return Err(in_cue(cue_fault()));
        }
        let library = library(alias.group);
        if area.overlaps(&library.range) {
            return Err(in_cue(cue_fault()));
        }
        let source = CueLibrary {
            region: common.slice(library.range).map_err(in_cue)?,
            directory_end: library.directory_end,
        };
        let clip = clip(source, definition, resources, &mut used).map_err(in_cue)?;
        clips.insert(definition.cue, clip);
    }
    Ok((clips, aliases))
}

#[derive(Clone, Copy)]
struct CueLibrary<'rom> {
    region: Region<'rom>,
    directory_end: usize,
}

fn clip(
    source: CueLibrary<'_>,
    definition: CueSource,
    resources: &mut Resources<'_, '_>,
    used: &mut Vec<Range<usize>>,
) -> Result<EffectClip, Refused> {
    let CueLibrary {
        region,
        directory_end,
    } = source;
    let index = usize::from(definition.alias.byte.checked_sub(1).ok_or_else(cue_fault)?);
    let entry = region.start.saturating_add(index.saturating_mul(2));
    let directory = region.slice(region.start..directory_end)?;
    let list = directory.offset(entry)?;
    let region = region.slice(directory_end..region.end())?;
    let head = list.saturating_add(definition.parts.saturating_mul(2));
    let roots = (0..definition.parts)
        .map(|part| region.offset(list.saturating_add(part.saturating_mul(2))))
        .collect::<Result<Vec<_>, _>>()?;
    if roots.first() != Some(&head)
        || roots
            .windows(2)
            .any(|pair| matches!(pair, [first, second] if first >= second))
    {
        return Err(cue_fault());
    }

    let mut end = head;
    let mut parts = Vec::new();
    for (root, limit) in roots
        .iter()
        .copied()
        .zip(roots.iter().copied().skip(1).chain([region.end()]))
    {
        if root != end {
            return Err(cue_fault());
        }
        let reader = Reader {
            region: region.slice(root..limit)?,
            at: root,
        };
        let (result, next) = part(reader, resources)?;
        end = next;
        parts.push(result);
    }
    if used.iter().any(|old| list < old.end && old.start < end) {
        return Err(cue_fault());
    }
    used.push(list..end);
    Ok(EffectClip { parts })
}

fn part(
    mut reader: Reader<'_>,
    resources: &mut Resources<'_, '_>,
) -> Result<(EffectPartContent, usize), Refused> {
    let mut spans = Vec::new();
    let mut loop_point = None;
    let mut motion: Option<PitchMotion> = None;
    let loop_start = loop {
        let [opcode] = reader.take()?;
        match opcode {
            0xff if loop_point.is_none() => break None,
            0xfb => break Some(loop_point.unwrap_or(0)),
            0xfe if loop_point.is_none() && reader.take::<1>()? == [0] => {
                loop_point = Some(spans.len());
            }
            0xf5 if motion.is_none() && spans.is_empty() => {
                let [speed, target] = reader.take()?;
                motion = Some(PitchMotion {
                    speed: NonZeroU8::new(speed).ok_or_else(effect_fault)?,
                    target: pitch(target)?,
                });
            }
            0..=0xf4 => {
                spans.push(span(&mut reader, resources, opcode, motion.clone())?);
            }
            _ => return Err(effect_fault()),
        }
    };
    if spans.is_empty() || matches!(loop_start, Some(index) if index >= spans.len()) {
        return Err(effect_fault());
    }
    Ok((EffectPartContent { spans, loop_start }, reader.at))
}

fn span(
    reader: &mut Reader<'_>,
    resources: &mut Resources<'_, '_>,
    instrument: u8,
    motion: Option<PitchMotion>,
) -> Result<EffectSpan, Refused> {
    let [_, _, note, duration] = reader.take()?;
    let pitch = pitch(note)?;
    if matches!(&motion, Some(slide) if slide.target.get() <= pitch.get()) {
        return Err(effect_fault());
    }
    Ok(EffectSpan {
        duration: EffectTurns(NonZeroU8::new(duration).ok_or_else(effect_fault)?),
        pitch,
        timbre: resources.instrument(instrument)?,
        motion,
    })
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
