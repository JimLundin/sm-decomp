//! Import Ceres Ridley's ordinary sprite maps from the player's cartridge.

use crate::reader::{Place, Reader, Refused, Why};
use crate::rom::Lorom;
use data::assets::ridley_picture::{Art, BodyLooks};
use data::assets::world::Pair;
use data::spritemap::{ExtendedMap, ExtendedPiece, Spritemap};

const BANK: u8 = 0xa6;
const WINGS: u16 = 0xdb02;
const TIPS: u16 = 0xdcba;

/// Read the ordinary fight's art and validate its maps.
///
/// # Errors
/// Returns the source or shape fault for malformed art.
pub fn import(rom: Lorom<'_>) -> Result<Art, Refused> {
    let read = Reader::new(rom, "Ceres Ridley art");
    let wings = |side: usize| {
        let name = format!("Ceres Ridley wings side {side}");
        let read = read.record(&name);
        let counts = [6, 5, 3, 3, 5, 6, 5, 3, 3, 5];
        let addresses = Place::new(BANK, WINGS);
        maps(
            read,
            counts.into_iter().enumerate().map(|(beat, count)| {
                let pointer = pointer(
                    read,
                    addresses,
                    side.saturating_mul(counts.len())
                        .saturating_add(beat)
                        .saturating_mul(2),
                )?;
                simple(read, pointer, count)
            }),
        )
    };
    let extended = |name, at, count| extended(read.record(name), Place::new(BANK, at), count);
    let baby = read.record("Ceres Ridley baby");
    let links = read.record("Ceres Ridley tail links");
    let tip = read.record("Ceres Ridley tail tip");
    Ok(Art {
        baby: maps(
            baby,
            [0xbffd, 0xc018, 0xc033].map(|at| simple(baby, Place::new(BANK, at), 5)),
        )?,
        wings: [wings(0)?, wings(1)?],
        links: maps(
            links,
            [0xdc90, 0xdc97, 0xdc9e].map(|at| simple(links, Place::new(BANK, at), 1)),
        )?,
        tip: maps(
            tip,
            (0_usize..16).map(|look| {
                simple(
                    tip,
                    pointer(tip, Place::new(BANK, TIPS), look.saturating_mul(2))?,
                    1,
                )
            }),
        )?,
        left: BodyLooks {
            rest: extended("Ceres Ridley left rest", 0xe983, 4)?,
            open: extended("Ceres Ridley left open", 0xe9c7, 4)?,
            wide: extended("Ceres Ridley left wide", 0xe9e9, 4)?,
            takeoff1: extended("Ceres Ridley left takeoff1", 0xea4f, 4)?,
            takeoff2: extended("Ceres Ridley left takeoff2", 0xea71, 4)?,
        },
        right: BodyLooks {
            rest: extended("Ceres Ridley right rest", 0xe9a5, 4)?,
            open: extended("Ceres Ridley right open", 0xea0b, 4)?,
            wide: extended("Ceres Ridley right wide", 0xea2d, 4)?,
            takeoff1: extended("Ceres Ridley right takeoff1", 0xea93, 4)?,
            takeoff2: extended("Ceres Ridley right takeoff2", 0xeab5, 4)?,
        },
        front: extended("Ceres Ridley front", 0xead7, 1)?,
        attached_door: crate::actors::attached_ridley_door(rom)?,
    })
}

fn maps<const N: usize>(
    read: Reader<'_>,
    input: impl IntoIterator<Item = Result<Spritemap, Refused>>,
) -> Result<[Spritemap; N], Refused> {
    let maps = input.into_iter().collect::<Result<Vec<_>, _>>()?;
    maps.try_into().map_err(|_| read.refused(Why::Layout))
}

fn simple(read: Reader<'_>, at: Place, count: usize) -> Result<Spritemap, Refused> {
    if usize::from(read.word(at)?) != count {
        return Err(read.refused(Why::Layout));
    }
    read.spritemap(at)
}

fn extended(read: Reader<'_>, at: Place, count: usize) -> Result<Vec<ExtendedMap>, Refused> {
    if usize::from(read.word(at)?) != count {
        return Err(read.refused(Why::Layout));
    }
    (0..count)
        .map(|index| {
            const SUBMAP_BYTES: usize = 8;
            let start = index.saturating_mul(SUBMAP_BYTES).saturating_add(2);
            let map = pointer(read, at, start.saturating_add(4))?;
            let count = usize::from(read.word(map)?);
            if !(1..=32).contains(&count) {
                return Err(read.refused(Why::Layout));
            }
            let entries = read.advance(map, 2)?;
            let pieces = read
                .bytes(entries, count.saturating_mul(5))?
                .as_chunks::<5>()
                .0
                .iter()
                .map(|&bytes| {
                    let [low, high, ..] = bytes;
                    ExtendedPiece {
                        sprite: crate::spritemap::entry(bytes),
                        x_word: u16::from_le_bytes([low, high]),
                    }
                })
                .collect();
            Ok(ExtendedMap {
                offset: Pair {
                    x: read.word(read.advance(at, start)?)?.cast_signed(),
                    y: read
                        .word(read.advance(at, start.saturating_add(2))?)?
                        .cast_signed(),
                },
                pieces,
            })
        })
        .collect()
}

fn pointer(read: Reader<'_>, at: Place, offset: usize) -> Result<Place, Refused> {
    Ok(Place::new(BANK, read.word(read.advance(at, offset)?)?))
}

#[cfg(test)]
mod tests;
