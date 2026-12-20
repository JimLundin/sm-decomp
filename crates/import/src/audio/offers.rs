mod sources;

use crate::reader::{Place, Reader, Refused, Why};
use crate::rom::{Lorom, address_from_long};
use data::assets::audio::{
    CueAlias, CueAllowance, CueId, EffectBank, EffectBankRow, EffectOccasion, EffectOffer,
    SoundGroup,
};
use std::collections::BTreeSet;

use sources::CUES;

struct CueSource {
    cue: CueId,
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

/// Resolve the admitted native cue number within its sender's queue.
#[must_use]
pub fn cue_for_native(group: SoundGroup, byte: u8) -> Option<CueId> {
    native_source(CueAlias { group, byte }).map(|source| source.cue)
}

fn native_source(alias: CueAlias) -> Option<&'static CueSource> {
    CUES.iter().find(|source| source.alias == alias)
}

pub(super) fn native_alias(cue: CueId) -> Option<CueAlias> {
    cue_source(cue).map(|source| source.alias)
}

fn cue_source(cue: CueId) -> Option<&'static CueSource> {
    CUES.iter().find(|source| source.cue == cue)
}

pub(super) fn decode(rom: Lorom<'_>) -> Result<EffectBank, Refused> {
    let mut rows = Vec::new();
    let mut aliases = BTreeSet::new();
    let mut cues = BTreeSet::new();
    for entry in CUES {
        let CueSource {
            cue,
            alias,
            sources,
        } = *entry;
        let record = format!("effect offers {cue:?}");
        let read = Reader::new(rom, &record);
        if alias.byte == 0 || !aliases.insert((alias.group, alias.byte)) || !cues.insert(cue) {
            return Err(read.refused(Why::Layout));
        }
        for source in sources {
            add_rows(read, entry, source, &mut rows)?;
        }
    }
    EffectBank::new(rows).map_err(|_| Refused::new("effect bank", Why::Layout))
}

fn add_rows(
    read: Reader<'_>,
    entry: &CueSource,
    source: &Source,
    rows: &mut Vec<EffectBankRow>,
) -> Result<(), Refused> {
    let CueSource { cue, alias, .. } = *entry;
    let row = |occasion, allowance| EffectBankRow::new(cue, alias.group, occasion, allowance);
    match *source {
        Source::Calls {
            occasion,
            addresses,
            load,
        } => rows.push(row(occasion, call_allowance(read, alias, addresses, load)?)),
        Source::SpinRestart(at) => {
            let allowance = read_call(read, alias, at, Load::Immediate)?;
            if allowance != CueAllowance::Nine {
                return Err(read.refused(Why::Layout));
            }
            rows.push(row(EffectOccasion::PassageSpinRestart, allowance));
            // The retained hurt rule uses six at the same native restart.
            rows.push(row(EffectOccasion::HurtSpinRestart, CueAllowance::Six));
        }
        Source::Block {
            occasion,
            opcode,
            scripts,
        } => {
            let allowance = block_allowance(read, alias, opcode, scripts)?;
            rows.push(row(occasion, allowance));
        }
        // Authored for the constructed Shutter. Door supplies its native identity.
        Source::Shutter => {
            rows.push(row(EffectOccasion::ShutterOpening, CueAllowance::One));
        }
    }
    Ok(())
}

fn block_allowance(
    read: Reader<'_>,
    alias: CueAlias,
    opcode: u16,
    scripts: &[u16],
) -> Result<CueAllowance, Refused> {
    let (group, allowance) = block_dispatch(read, opcode)?;
    if group != alias.group {
        return Err(read.refused(Why::Layout));
    }
    for &script in scripts {
        let at = Place::new(BLOCK_BANK, script);
        if read.word(at)? != opcode || block_number(read, at)? != alias.byte {
            return Err(read.refused(Why::Unknown));
        }
    }
    Ok(allowance)
}

const LOAD_IMMEDIATE: u8 = 0xa9;
const LOAD_INDEXED_Y: u8 = 0xb9;
const STORE_LONG: u8 = 0x8f;
const CALL_LONG: u8 = 0x22;
const QUEUE_BANK: u8 = 0x80;
const QUEUE_ENTRIES: [(SoundGroup, u16); 3] = [
    (SoundGroup::Action, 0x9021),
    (SoundGroup::Ambient, 0x90a3),
    (SoundGroup::Contact, 0x9125),
];
const ALLOWANCE_ENTRIES: [u16; 5] = [0, 0x0a, 0x14, 0x1e, 0x28];
const ALLOWANCE_LOAD: usize = 6;

fn read_enqueue(read: Reader<'_>, at: Place) -> Result<(SoundGroup, CueAllowance), Refused> {
    let [opcode, low, high, bank] = read.array(at)?;
    if opcode != CALL_LONG || bank != QUEUE_BANK {
        return Err(read.refused(Why::Unknown));
    }
    let target = address_from_long([low, high, bank]);
    let (group, _) = QUEUE_ENTRIES
        .into_iter()
        .find(|&(_, start)| {
            matches!(target.offset.checked_sub(start), Some(relative) if ALLOWANCE_ENTRIES.contains(&relative))
        })
        .ok_or_else(|| read.refused(Why::Unknown))?;
    let [opcode, count] = read.array(read.advance(target, ALLOWANCE_LOAD)?)?;
    if opcode != LOAD_IMMEDIATE {
        return Err(read.refused(Why::Unknown));
    }
    let allowance = CueAllowance::from_count(count).map_err(|_| read.refused(Why::Range))?;
    Ok((group, allowance))
}

fn before(read: Reader<'_>, at: Place, bytes: u16) -> Result<Place, Refused> {
    let offset = at
        .offset
        .checked_sub(bytes)
        .ok_or_else(|| read.refused(Why::Outside))?;
    Ok(Place::new(at.bank, offset))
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
            if read.byte(before(read, call, 4)?)? != STORE_LONG {
                return Err(read.refused(Why::Unknown));
            }
            read.operand(before(read, call, 7)?, LOAD_IMMEDIATE)?
        }
        Load::IndexedPowerBeam => {
            let table = read.operand(before(read, call, 3)?, LOAD_INDEXED_Y)?;
            if table != 0xc28f {
                return Err(read.refused(Why::Unknown));
            }
            // The ordinary uncharged Power beam uses the first table entry.
            read.word(Place::new(bank, table))?
        }
    };
    let (group, allowance) = read_enqueue(read, call)?;
    if cue != u16::from(alias.byte) || group != alias.group {
        return Err(read.refused(Why::Unknown));
    }
    Ok(allowance)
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
        if read_call(read, alias, address, load)? != allowance {
            return Err(read.refused(Why::Layout));
        }
    }
    Ok(allowance)
}

const BLOCK_BANK: u8 = 0x84;
const FIRST_BLOCK_SOUND: u16 = 0x8c07;
const LAST_BLOCK_SOUND: u16 = 0x8c85;
const BLOCK_SOUND_STRIDE: u16 = 9;

fn block_dispatch(read: Reader<'_>, opcode: u16) -> Result<(SoundGroup, CueAllowance), Refused> {
    let wrapper = Place::new(BLOCK_BANK, opcode);
    if read.operand(wrapper, LOAD_INDEXED_Y)? != 0 {
        return Err(read.refused(Why::Unknown));
    }
    read_enqueue(read, read.advance(wrapper, 3)?)
}

fn block_number(read: Reader<'_>, at: Place) -> Result<u8, Refused> {
    read.byte(read.advance(at, 2)?)
}

pub(crate) fn block_offer(
    read: Reader<'_>,
    at: Place,
    opcode: u16,
) -> Result<Option<EffectOffer>, Refused> {
    if !(FIRST_BLOCK_SOUND..=LAST_BLOCK_SOUND).contains(&opcode)
        || !opcode
            .saturating_sub(FIRST_BLOCK_SOUND)
            .is_multiple_of(BLOCK_SOUND_STRIDE)
    {
        return Ok(None);
    }
    let (group, _) = block_dispatch(read, opcode)?;
    let byte = block_number(read, at)?;
    let source =
        native_source(CueAlias { group, byte }).ok_or_else(|| read.refused(Why::Unknown))?;
    source
        .sources
        .iter()
        .find_map(|binding| match *binding {
            Source::Block {
                occasion,
                opcode: binding,
                ..
            } if binding == opcode => Some(EffectOffer::new(source.cue, occasion)),
            Source::Block { .. }
            | Source::Calls { .. }
            | Source::SpinRestart(_)
            | Source::Shutter => None,
        })
        .map(Some)
        .ok_or_else(|| read.refused(Why::Unknown))
}

pub(crate) fn discovery_offers(rom: Lorom<'_>) -> Result<[EffectOffer; 2], Refused> {
    let read = Reader::new(rom, "discovery sound");
    let offer = |cue| {
        let source = cue_source(cue).ok_or_else(|| read.refused(Why::Unknown))?;
        let Some(Source::Calls {
            occasion: EffectOccasion::Usual,
            addresses,
            load,
        }) = source.sources.first()
        else {
            return Err(read.refused(Why::Layout));
        };
        call_allowance(read, source.alias, addresses, *load)?;
        Ok(EffectOffer::usual(cue))
    };
    Ok([offer(CueId::DiscoveryHatch)?, offer(CueId::DiscoveryCry)?])
}

#[cfg(test)]
mod tests;
