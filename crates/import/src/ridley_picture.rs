use crate::figure::{ContactFamily, actor_figure};
use crate::reader::{Place, Reader, Refused, Why};
use crate::rom::Lorom;
use actors::bosses::ridley::art::{BodyPart, LinkFigure, RidleyArt, TIP_LOOKS, WingFigures};
use actors::bosses::ridley::baby::BabyLook;
use actors::bosses::ridley::roar::RidleyLook;
use data::assets::ridley_picture::Art;
use data::spritemap::SpriteFigure;
use enum_map::enum_map;

const BANK: u8 = 0xa6;
const WINGS: u16 = 0xdb02;
const TIPS: u16 = 0xdcba;

pub fn import(rom: Lorom<'_>) -> Result<Art, Refused> {
    let read = Reader::new(rom, "Ceres Ridley art");
    let mut contacts = ContactFamily::default();
    let mut body = |at| extended(read, Place::new(BANK, at), 4, &mut contacts);
    let bodies = enum_map! {
        RidleyLook::Rest => body(0xe983)?,
        RidleyLook::Open => body(0xe9c7)?,
        RidleyLook::Wide => body(0xe9e9)?,
        RidleyLook::TakeOff1 => body(0xea4f)?,
        RidleyLook::TakeOff2 => body(0xea71)?,
    };
    let right = enum_map! {
        RidleyLook::Rest => body(0xe9a5)?,
        RidleyLook::Open => body(0xea0b)?,
        RidleyLook::Wide => body(0xea2d)?,
        RidleyLook::TakeOff1 => body(0xea93)?,
        RidleyLook::TakeOff2 => body(0xeab5)?,
    };
    let front = extended(read, Place::new(BANK, 0xead7), 1, &mut contacts)?;
    let baby = |offset| {
        let baby = read.record("Ceres Ridley baby");
        let simple = baby.spritemap(Place::new(BANK, offset))?;
        if simple.entries.len() != 5 {
            return Err(baby.refused(Why::Layout));
        }
        simple.figure().ok_or_else(|| baby.refused(Why::Range))
    };
    let link = |offset| {
        simple(
            read.record("Ceres Ridley tail links"),
            Place::new(BANK, offset),
            1,
        )
    };
    let tip = read.record("Ceres Ridley tail tip");
    let ordinary = RidleyArt {
        babies: enum_map! {
            BabyLook::First => baby(0xbffd)?,
            BabyLook::Second => baby(0xc018)?,
            BabyLook::Third => baby(0xc033)?,
        },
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
        ordinary,
        right,
        front,
    })
}

fn wings(
    read: Reader<'_>,
    side: usize,
) -> Result<[SpriteFigure; actors::bosses::ridley::art::WING_BEATS], Refused> {
    let read = read.record("Ceres Ridley wings");
    let counts = [6, 5, 3, 3, 5, 6, 5, 3, 3, 5];
    maps(
        read,
        counts.into_iter().enumerate().map(|(beat, count)| {
            let index = side.saturating_mul(counts.len()).saturating_add(beat);
            simple(
                read,
                pointer(read, Place::new(BANK, WINGS), index.saturating_mul(2))?,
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
            if !(1..=32).contains(&figure.pieces().len()) {
                return Err(read.refused(Why::Layout));
            }
            Ok(BodyPart { offset, figure })
        })
        .collect()
}

fn pointer(read: Reader<'_>, at: Place, offset: usize) -> Result<Place, Refused> {
    Ok(Place::new(BANK, read.word(read.advance(at, offset)?)?))
}

#[cfg(test)]
mod tests;
