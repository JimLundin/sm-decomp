mod programs;

use crate::figure::{ContactFamily, actor_figure};
use crate::reader::{Place, Reader, Refused, Why};
use crate::rom::Lorom;
use actors::bosses::ridley::art::{BodyPart, LinkFigure, RidleyArt, TIP_LOOKS, WingFigures};
use actors::bosses::ridley::baby::BabyLook;
use actors::bosses::ridley::roar::RidleyLook;
use data::assets::ridley_picture::Art;
use data::spritemap::SpriteFigure;
use enum_map::{EnumMap, enum_map};

const BANK: u8 = 0xa6;
const WINGS: u16 = 0xdb02;
const TIPS: u16 = 0xdcba;

const BODIES: [(RidleyLook, u16, u16); 5] = [
    (RidleyLook::Rest, 0xe983, 0xe9a5),
    (RidleyLook::Open, 0xe9c7, 0xea0b),
    (RidleyLook::Wide, 0xe9e9, 0xea2d),
    (RidleyLook::TakeOff1, 0xea4f, 0xea93),
    (RidleyLook::TakeOff2, 0xea71, 0xeab5),
];
const BABIES: [(BabyLook, u16); 3] = [
    (BabyLook::First, 0xbffd),
    (BabyLook::Second, 0xc018),
    (BabyLook::Third, 0xc033),
];

pub fn import(rom: Lorom<'_>) -> Result<Art, Refused> {
    let read = Reader::new(rom, "Ceres Ridley art");
    let mut contacts = ContactFamily::default();
    let mut bodies = EnumMap::from_fn(|_| Vec::new());
    let mut right = EnumMap::from_fn(|_| Vec::new());
    for (look, left, other) in BODIES {
        bodies[look] = extended(read, Place::new(BANK, left), 4, &mut contacts)?;
        right[look] = extended(read, Place::new(BANK, other), 4, &mut contacts)?;
    }
    let front = extended(read, Place::new(BANK, 0xead7), 1, &mut contacts)?;
    let baby = read.record("Ceres Ridley baby");
    let mut babies = EnumMap::from_fn(|_| SpriteFigure::EMPTY);
    for (look, offset) in BABIES {
        let simple = baby.spritemap(Place::new(BANK, offset))?;
        if simple.entries.len() != 5 {
            return Err(baby.refused(Why::Layout));
        }
        babies[look] = simple.figure().ok_or_else(|| baby.refused(Why::Range))?;
    }
    let link = |offset| {
        simple(
            read.record("Ceres Ridley tail links"),
            Place::new(BANK, offset),
            1,
        )
    };
    let tip = read.record("Ceres Ridley tail tip");
    let ordinary = RidleyArt {
        babies,
        wings: WingFigures {
            left: wings(read, 0)?,
            right: wings(read, 1)?,
        },
        links: enum_map! {
            LinkFigure::Base => link(0xdc90)?,
            LinkFigure::Middle => link(0xdc97)?,
            LinkFigure::Outer => link(0xdc9e)?,
        },
        tips: maps(
            tip,
            (0..TIP_LOOKS).map(|look| {
                simple(
                    tip,
                    pointer(tip, Place::new(BANK, TIPS), look.saturating_mul(2))?,
                    1,
                )
            }),
        )?,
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

fn wings(
    read: Reader<'_>,
    side: usize,
) -> Result<[SpriteFigure; actors::bosses::ridley::art::WING_BEATS], Refused> {
    let wings_reader = read.record("Ceres Ridley wings");
    let counts = [6, 5, 3, 3, 5, 6, 5, 3, 3, 5];
    maps(
        wings_reader,
        counts.into_iter().enumerate().map(|(beat, count)| {
            let index = side.saturating_mul(counts.len()).saturating_add(beat);
            simple(
                wings_reader,
                pointer(
                    wings_reader,
                    Place::new(BANK, WINGS),
                    index.saturating_mul(2),
                )?,
                count,
            )
        }),
    )
}

fn simple(read: Reader<'_>, at: Place, count: usize) -> Result<SpriteFigure, Refused> {
    if usize::from(read.word(at)?) != count {
        return Err(read.refused(Why::Layout));
    }
    actor_figure(read, &read.spritemap(at)?, Vec::new())
}

fn maps<const N: usize>(
    read: Reader<'_>,
    input: impl IntoIterator<Item = Result<SpriteFigure, Refused>>,
) -> Result<[SpriteFigure; N], Refused> {
    let maps = input.into_iter().collect::<Result<Vec<_>, _>>()?;
    maps.try_into().map_err(|_| read.refused(Why::Layout))
}

fn extended(
    read: Reader<'_>,
    at: Place,
    count: usize,
    contacts: &mut ContactFamily,
) -> Result<Vec<BodyPart>, Refused> {
    if usize::from(read.word(at)?) != count {
        return Err(read.refused(Why::Layout));
    }
    (0..count)
        .map(|index| {
            let (offset, figure) = contacts.part(read, at, index)?;
            if (1..=32).contains(&figure.pieces().len()) {
                Ok(BodyPart { offset, figure })
            } else {
                Err(read.refused(Why::Layout))
            }
        })
        .collect()
}

fn pointer(read: Reader<'_>, at: Place, offset: usize) -> Result<Place, Refused> {
    Ok(Place::new(BANK, read.word(read.advance(at, offset)?)?))
}

#[cfg(test)]
mod tests;
