mod sources;

use crate::reader::{Reader, Refused, RomAddress, Why};
use crate::rom::{Lorom, address_from_long};
use data::assets::audio::{
    CueAlias, CueAllowance, CueId, EffectBank, EffectBankRow, EffectOccasion, EffectOffer,
    SoundGroup,
};
use std::collections::BTreeMap;
use std::num::NonZeroU8;

use enum_map::EnumMap;
use sources::cue_source;

struct CueSource {
    alias: CueAlias,
    sources: &'static [Source],
}

enum Source {
    Calls {
        occasion: EffectOccasion,
        addresses: &'static [u32],
        load: Load,
    },
    SpinRestart(u32),
    Block {
        occasion: EffectOccasion,
        opcode: u16,
        scripts: &'static [u16],
    },
    Shutter,
}

#[derive(Clone, Copy)]
enum Load {
    Immediate,
    BeforeStore,
    IndexedPowerBeam,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct NativeCue {
    group: SoundGroup,
    byte: NonZeroU8,
}

impl NativeCue {
    fn from_alias(alias: CueAlias) -> Option<Self> {
        Some(Self {
            group: alias.group,
            byte: NonZeroU8::new(alias.byte)?,
        })
    }
}

struct CueIndex {
    cues: BTreeMap<NativeCue, CueId>,
}

fn index_cues(sources: &EnumMap<CueId, CueSource>) -> Option<CueIndex> {
    sources
        .iter()
        .try_fold(BTreeMap::new(), |map, (cue, row)| with_cue(map, cue, row))
        .map(|cues| CueIndex { cues })
}

fn with_cue(
    mut cues: BTreeMap<NativeCue, CueId>,
    cue: CueId,
    entry: &CueSource,
) -> Option<BTreeMap<NativeCue, CueId>> {
    let key = NativeCue::from_alias(entry.alias)?;
    match cues.insert(key, cue) {
        None => Some(cues),
        Some(_) => None,
    }
}

impl CueIndex {
    fn cue(&self, alias: CueAlias) -> Option<CueId> {
        self.cues.get(&NativeCue::from_alias(alias)?).copied()
    }
}

#[must_use]
pub fn cue_for_native(group: SoundGroup, byte: u8) -> Option<CueId> {
    index_cues(&EnumMap::from_fn(cue_source))?.cue(CueAlias { group, byte })
}

pub(super) const fn native_alias(cue: CueId) -> CueAlias {
    cue_source(cue).alias
}

pub(super) fn decode(rom: Lorom<'_>) -> Result<EffectBank, Refused> {
    let cues = EnumMap::from_fn(cue_source);
    let _ = index_cues(&cues).ok_or_else(|| Refused::new("effect aliases", Why::Layout))?;
    let rows: Vec<EffectBankRow> = cues
        .iter()
        .map(|(cue, entry)| cue_rows(rom, cue, entry))
        .collect::<Result<Vec<Vec<EffectBankRow>>, Refused>>()?
        .into_iter()
        .flatten()
        .collect();
    EffectBank::new(&rows).map_err(|_| Refused::new("effect bank", Why::Layout))
}

fn cue_rows(rom: Lorom<'_>, cue: CueId, entry: &CueSource) -> Result<Vec<EffectBankRow>, Refused> {
    let record = format!("effect offers {cue:?}");
    let read = Reader::new(rom, &record);
    Ok(entry
        .sources
        .iter()
        .map(|source| source_rows(read, cue, source))
        .collect::<Result<Vec<Vec<EffectBankRow>>, Refused>>()?
        .into_iter()
        .flatten()
        .collect())
}

fn source_rows(
    read: Reader<'_>,
    cue: CueId,
    source: &Source,
) -> Result<Vec<EffectBankRow>, Refused> {
    let alias = native_alias(cue);
    let row = |occasion, allowance| EffectBankRow::new(cue, alias.group, occasion, allowance);
    match source {
        &Source::Calls {
            occasion,
            addresses,
            load,
        } => Ok(Vec::from([row(
            occasion,
            call_allowance(read, alias, addresses, load)?,
        )])),
        &Source::SpinRestart(at) => spin_restart(read, cue, at),
        &Source::Block {
            occasion,
            opcode,
            scripts,
        } => Ok(Vec::from([row(
            occasion,
            block_allowance(read, alias, opcode, scripts)?,
        )])),
        Source::Shutter => Ok(Vec::from([row(
            EffectOccasion::ShutterOpening,
            CueAllowance::One,
        )])),
    }
}

fn spin_restart(read: Reader<'_>, cue: CueId, at: u32) -> Result<Vec<EffectBankRow>, Refused> {
    let alias = native_alias(cue);
    let allowance = read_call(read, alias, at, Load::Immediate)?;
    if allowance == CueAllowance::Nine {
        Ok(())
    } else {
        Err(read.refused(Why::Layout))
    }?;
    Ok(Vec::from([
        EffectBankRow::new(
            cue,
            alias.group,
            EffectOccasion::PassageSpinRestart,
            allowance,
        ),
        EffectBankRow::new(
            cue,
            alias.group,
            EffectOccasion::HurtSpinRestart,
            CueAllowance::Six,
        ),
    ]))
}

fn block_allowance(
    read: Reader<'_>,
    alias: CueAlias,
    opcode: u16,
    scripts: &[u16],
) -> Result<CueAllowance, Refused> {
    let Enqueue { group, allowance } = block_dispatch(read, opcode)?;
    if group == alias.group {
        Ok(())
    } else {
        Err(read.refused(Why::Layout))
    }?;
    for &script in scripts {
        let at = RomAddress::new(BLOCK_BANK, script);
        if read.word(at)? != opcode || block_number(read, at)? != alias.byte {
            Err(read.refused(Why::Unknown))
        } else {
            Ok(())
        }?;
    }
    Ok(allowance)
}

const LOAD_IMMEDIATE: u8 = 0xa9;
const LOAD_INDEXED_Y: u8 = 0xb9;
const STORE_LONG: u8 = 0x8f;
const CALL_LONG: u8 = 0x22;
const QUEUE_BANK: u8 = 0x80;
struct QueueEntry {
    group: SoundGroup,
    start: u16,
}

const QUEUE_ENTRIES: [QueueEntry; 3] = [
    QueueEntry {
        group: SoundGroup::Action,
        start: 0x9021,
    },
    QueueEntry {
        group: SoundGroup::Ambient,
        start: 0x90a3,
    },
    QueueEntry {
        group: SoundGroup::Contact,
        start: 0x9125,
    },
];

struct Enqueue {
    group: SoundGroup,
    allowance: CueAllowance,
}
const ALLOWANCE_ENTRIES: [u16; 5] = [0, 0x0a, 0x14, 0x1e, 0x28];
const ALLOWANCE_LOAD: usize = 6;

fn read_enqueue(read: Reader<'_>, at: RomAddress) -> Result<Enqueue, Refused> {
    let [opcode, low, high, bank] = read.array(at)?;
    if opcode == CALL_LONG && bank == QUEUE_BANK {
        Ok(())
    } else {
        Err(read.refused(Why::Unknown))
    }?;
    let target = address_from_long([low, high, bank]);
    let QueueEntry { group, .. } = QUEUE_ENTRIES
        .into_iter()
        .find(|entry| matches!(target.offset.checked_sub(entry.start), Some(relative) if ALLOWANCE_ENTRIES.contains(&relative)))
        .ok_or_else(|| read.refused(Why::Unknown))?;
    let [instruction, count] = read.array(read.advance(target, ALLOWANCE_LOAD)?)?;
    if instruction == LOAD_IMMEDIATE {
        Ok(())
    } else {
        Err(read.refused(Why::Unknown))
    }?;
    let allowance = CueAllowance::from_count(count).map_err(|_| read.refused(Why::Range))?;
    Ok(Enqueue { group, allowance })
}

fn before(read: Reader<'_>, at: RomAddress, bytes: u16) -> Result<RomAddress, Refused> {
    let offset = at
        .offset
        .checked_sub(bytes)
        .ok_or_else(|| read.refused(Why::Outside))?;
    Ok(RomAddress::new(at.bank, offset))
}

fn read_call(
    read: Reader<'_>,
    alias: CueAlias,
    address: u32,
    load: Load,
) -> Result<CueAllowance, Refused> {
    let [low, high, bank, _] = address.to_le_bytes();
    let call = address_from_long([low, high, bank]);
    let cue = match load {
        Load::Immediate => read.operand(before(read, call, 3)?, LOAD_IMMEDIATE)?,
        Load::BeforeStore => {
            if read.byte(before(read, call, 4)?)? == STORE_LONG {
                Ok(())
            } else {
                Err(read.refused(Why::Unknown))
            }?;
            read.operand(before(read, call, 7)?, LOAD_IMMEDIATE)?
        }
        Load::IndexedPowerBeam => {
            let table = read.operand(before(read, call, 3)?, LOAD_INDEXED_Y)?;
            if table == 0xc28f {
                Ok(())
            } else {
                Err(read.refused(Why::Unknown))
            }?;
            read.word(RomAddress::new(bank, table))?
        }
    };
    let Enqueue { group, allowance } = read_enqueue(read, call)?;
    if cue != u16::from(alias.byte) || group != alias.group {
        Err(read.refused(Why::Unknown))
    } else {
        Ok(allowance)
    }
}

fn call_allowance(
    read: Reader<'_>,
    alias: CueAlias,
    addresses: &[u32],
    load: Load,
) -> Result<CueAllowance, Refused> {
    let (&first, rest) = addresses
        .split_first()
        .ok_or_else(|| read.refused(Why::Layout))?;
    let allowance = read_call(read, alias, first, load)?;
    for &address in rest {
        if read_call(read, alias, address, load)? == allowance {
            Ok(())
        } else {
            Err(read.refused(Why::Layout))
        }?;
    }
    Ok(allowance)
}

const BLOCK_BANK: u8 = 0x84;
const FIRST_BLOCK_SOUND: u16 = 0x8c07;
const LAST_BLOCK_SOUND: u16 = 0x8c85;
const BLOCK_SOUND_STRIDE: u16 = 9;

fn block_dispatch(read: Reader<'_>, opcode: u16) -> Result<Enqueue, Refused> {
    let wrapper = RomAddress::new(BLOCK_BANK, opcode);
    if read.operand(wrapper, LOAD_INDEXED_Y)? != 0 {
        Err(read.refused(Why::Unknown))
    } else {
        read_enqueue(read, read.advance(wrapper, 3)?)
    }
}

fn block_number(read: Reader<'_>, at: RomAddress) -> Result<u8, Refused> {
    read.byte(read.advance(at, 2)?)
}

pub(crate) fn block_offer(
    read: Reader<'_>,
    at: RomAddress,
    opcode: u16,
) -> Result<Option<EffectOffer>, Refused> {
    if (FIRST_BLOCK_SOUND..=LAST_BLOCK_SOUND).contains(&opcode)
        && opcode
            .saturating_sub(FIRST_BLOCK_SOUND)
            .is_multiple_of(BLOCK_SOUND_STRIDE)
    {
        bound_block_offer(read, at, opcode).map(Some)
    } else {
        Ok(None)
    }
}

fn bound_block_offer(
    read: Reader<'_>,
    at: RomAddress,
    opcode: u16,
) -> Result<EffectOffer, Refused> {
    let Enqueue { group, .. } = block_dispatch(read, opcode)?;
    let byte = block_number(read, at)?;
    let cue = cue_for_native(group, byte).ok_or_else(|| read.refused(Why::Unknown))?;
    cue_source(cue)
        .sources
        .iter()
        .find_map(|binding| match binding {
            &Source::Block {
                occasion,
                opcode: bound_opcode,
                ..
            } => {
                if bound_opcode == opcode {
                    Some(EffectOffer::new(cue, occasion))
                } else {
                    None
                }
            }
            Source::Calls { .. } | Source::SpinRestart(_) | Source::Shutter => None,
        })
        .ok_or_else(|| read.refused(Why::Unknown))
}

pub(crate) fn discovery_offers(rom: Lorom<'_>) -> Result<[EffectOffer; 2], Refused> {
    let read = Reader::new(rom, "discovery sound");
    let offer = |cue| {
        let source = cue_source(cue);
        let Some(&Source::Calls {
            occasion: EffectOccasion::Usual,
            addresses,
            load,
        }) = source.sources.first()
        else {
            return Err(read.refused(Why::Layout));
        };
        let _ = call_allowance(read, source.alias, addresses, load)?;
        Ok(EffectOffer::usual(cue))
    };
    Ok([offer(CueId::DiscoveryHatch)?, offer(CueId::DiscoveryCry)?])
}

#[cfg(test)]
mod tests;
