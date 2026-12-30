mod programs;

use crate::figure::{ContactFamily, PlacedFigure, actor_figure};
use crate::reader::{Reader, Refused, RomAddress, Why};
use crate::rom::Lorom;
use actors::bosses::ridley::art::{BodyPart, RidleyArt, TIP_LOOKS, WingFigures};
use actors::bosses::ridley::baby::BabyLook;
use actors::bosses::ridley::roar::RidleyLook;
use data::assets::ridley_picture::Art;
use data::spritemap::SpriteFigure;
use enum_map::EnumMap;

const BANK: u8 = 0xa6;
const WINGS: u16 = 0xdb02;
const TIPS: u16 = 0xdcba;

#[derive(Clone, Copy)]
struct BodyMaps {
    look: RidleyLook,
    left: u16,
    right: u16,
}

#[derive(Clone, Copy)]
struct BabyMap {
    look: BabyLook,
    offset: u16,
}

const BODIES: [BodyMaps; 5] = [
    BodyMaps {
        look: RidleyLook::Rest,
        left: 0xe983,
        right: 0xe9a5,
    },
    BodyMaps {
        look: RidleyLook::Open,
        left: 0xe9c7,
        right: 0xea0b,
    },
    BodyMaps {
        look: RidleyLook::Wide,
        left: 0xe9e9,
        right: 0xea2d,
    },
    BodyMaps {
        look: RidleyLook::TakeOff1,
        left: 0xea4f,
        right: 0xea93,
    },
    BodyMaps {
        look: RidleyLook::TakeOff2,
        left: 0xea71,
        right: 0xeab5,
    },
];
const BABIES: [BabyMap; 3] = [
    BabyMap {
        look: BabyLook::First,
        offset: 0xbffd,
    },
    BabyMap {
        look: BabyLook::Second,
        offset: 0xc018,
    },
    BabyMap {
        look: BabyLook::Third,
        offset: 0xc033,
    },
];

#[derive(Clone)]
struct BodyPair {
    left: Vec<BodyPart>,
    right: Vec<BodyPart>,
}

fn body_pair(
    read: Reader<'_>,
    look: RidleyLook,
    contacts: &mut ContactFamily,
) -> Result<BodyPair, Refused> {
    let maps = BODIES
        .into_iter()
        .find(|maps| maps.look == look)
        .ok_or_else(|| read.refused(Why::Unknown))?;
    Ok(BodyPair {
        left: extended(read, RomAddress::new(BANK, maps.left), 4, contacts)?,
        right: extended(read, RomAddress::new(BANK, maps.right), 4, contacts)?,
    })
}

fn baby_figure(baby: Reader<'_>, look: BabyLook) -> Result<SpriteFigure, Refused> {
    let offset = BABIES
        .into_iter()
        .find(|map| map.look == look)
        .map(|map| map.offset)
        .ok_or_else(|| baby.refused(Why::Unknown))?;
    let simple = baby.spritemap(RomAddress::new(BANK, offset))?;
    match simple.entries.as_slice() {
        [_, _, _, _, _] => simple.figure().ok_or_else(|| baby.refused(Why::Range)),
        _ => Err(baby.refused(Why::Layout)),
    }
}

pub fn import(rom: Lorom<'_>) -> Result<Art, Refused> {
    let read = Reader::new(rom, "Ceres Ridley art");
    let mut contacts = ContactFamily::default();
    let pairs = EnumMap::try_from_fn(|look| body_pair(read, look, &mut contacts))?;
    let bodies = pairs.clone().map(|_, pair| pair.left);
    let right = pairs.map(|_, pair| pair.right);
    let front = extended(read, RomAddress::new(BANK, 0xead7), 1, &mut contacts)?;
    let baby = read.record("Ceres Ridley baby");
    let babies = EnumMap::try_from_fn(|look| baby_figure(baby, look))?;
    let ordinary = RidleyArt {
        babies,
        wings: WingFigures {
            left: wings(read, 0)?,
            right: wings(read, 1)?,
        },
        links: EnumMap::from_array([
            tail_link(read, 0xdc90)?,
            tail_link(read, 0xdc97)?,
            tail_link(read, 0xdc9e)?,
        ]),
        tips: tail_tips(read)?,
        door: actor_figure(
            read.record("Ceres Ridley door"),
            &crate::actors::attached_ridley_door(rom)?,
            Vec::new(),
        )?,
        bodies,
        body_reactions: contacts.reactions,
    };
    Ok(Art {
        baby_program: programs::baby(rom)?,
        pictures: programs::pictures(rom)?,
        ordinary,
        right,
        front,
    })
}

fn tail_link(read: Reader<'_>, offset: u16) -> Result<SpriteFigure, Refused> {
    simple(
        read.record("Ceres Ridley tail links"),
        RomAddress::new(BANK, offset),
        1,
    )
}

fn tail_tips(read: Reader<'_>) -> Result<[SpriteFigure; TIP_LOOKS], Refused> {
    let tip = read.record("Ceres Ridley tail tip");
    maps(
        tip,
        (0..TIP_LOOKS)
            .map(|look| tail_tip(tip, look))
            .collect::<Result<Vec<SpriteFigure>, Refused>>()?,
    )
}

fn tail_tip(tip: Reader<'_>, look: usize) -> Result<SpriteFigure, Refused> {
    simple(
        tip,
        pointer(tip, RomAddress::new(BANK, TIPS), look.saturating_mul(2))?,
        1,
    )
}

fn wings(
    read: Reader<'_>,
    side: usize,
) -> Result<[SpriteFigure; actors::bosses::ridley::art::WING_BEATS], Refused> {
    let wings_reader = read.record("Ceres Ridley wings");
    maps(
        wings_reader,
        WING_PIECES
            .into_iter()
            .enumerate()
            .map(|(beat, count)| wing(wings_reader, side, beat, count))
            .collect::<Result<Vec<SpriteFigure>, Refused>>()?,
    )
}

const WING_PIECES: [usize; 10] = [6, 5, 3, 3, 5, 6, 5, 3, 3, 5];

fn wing(
    wings_reader: Reader<'_>,
    side: usize,
    beat: usize,
    count: usize,
) -> Result<SpriteFigure, Refused> {
    let index = side.saturating_mul(WING_PIECES.len()).saturating_add(beat);
    simple(
        wings_reader,
        pointer(
            wings_reader,
            RomAddress::new(BANK, WINGS),
            index.saturating_mul(2),
        )?,
        count,
    )
}

fn require_header_count(read: Reader<'_>, at: RomAddress, expected: usize) -> Result<(), Refused> {
    if usize::from(read.word(at)?) == expected {
        Ok(())
    } else {
        Err(read.refused(Why::Layout))
    }
}

fn simple(read: Reader<'_>, at: RomAddress, count: usize) -> Result<SpriteFigure, Refused> {
    require_header_count(read, at, count)?;
    actor_figure(read, &read.spritemap(at)?, Vec::new())
}

fn maps<const N: usize>(
    read: Reader<'_>,
    maps: Vec<SpriteFigure>,
) -> Result<[SpriteFigure; N], Refused> {
    maps.try_into().map_err(|_| read.refused(Why::Layout))
}

fn extended(
    read: Reader<'_>,
    at: RomAddress,
    count: usize,
    contacts: &mut ContactFamily,
) -> Result<Vec<BodyPart>, Refused> {
    require_header_count(read, at, count)?;
    (0..count)
        .map(|index| body_part(read, at, index, contacts))
        .collect()
}

fn body_part(
    read: Reader<'_>,
    at: RomAddress,
    index: usize,
    contacts: &mut ContactFamily,
) -> Result<BodyPart, Refused> {
    let PlacedFigure { offset, figure } = contacts.part(read, at, index)?;
    if (1..=32).contains(&figure.pieces().len()) {
        Ok(BodyPart { offset, figure })
    } else {
        Err(read.refused(Why::Layout))
    }
}

fn pointer(read: Reader<'_>, at: RomAddress, offset: usize) -> Result<RomAddress, Refused> {
    Ok(RomAddress::new(BANK, read.word(read.advance(at, offset)?)?))
}

#[cfg(test)]
mod tests;
