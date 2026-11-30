use data::assets::start::{Look, Picture};

use crate::reader::{Reader, Refused, Why};
use crate::rom::{Lorom, RomAddress};

const BLANK: RomAddress = RomAddress::new(0x80, 0x9CFA);
const DIGITS: RomAddress = RomAddress::new(0x80, 0x9DBF);
const FULL_TANK: RomAddress = RomAddress::new(0x80, 0x9BDD);
const EMPTY_TANK: RomAddress = RomAddress::new(0x80, 0x9BD4);
const RESERVE_SIGN: RomAddress = RomAddress::new(0x80, 0x998B);
const MISSILES_ICON: RomAddress = RomAddress::new(0x80, 0x99A3);
const SUPER_MISSILES_ICON: RomAddress = RomAddress::new(0x80, 0x99AF);
const POWER_BOMBS_ICON: RomAddress = RomAddress::new(0x80, 0x99B7);
const GRAPPLE_BEAM_ICON: RomAddress = RomAddress::new(0x80, 0x99BF);
const X_RAY_SCOPE_ICON: RomAddress = RomAddress::new(0x80, 0x99C7);
const MAP_BLANK: RomAddress = RomAddress::new(0x90, 0xAAAF);
const DIAGONAL: RomAddress = RomAddress::new(0x90, 0xAB01);

pub type Icon<const ACROSS: usize> = [[Look; ACROSS]; 2];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemIcons {
    pub missiles: Icon<3>,
    pub super_missiles: Icon<2>,
    pub power_bombs: Icon<2>,
    pub grapple_beam: Icon<2>,
    pub x_ray_scope: Icon<2>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HudPictures {
    pub blank: Picture,
    pub digits: [Look; 10],
    pub full_tank: Look,
    pub empty_tank: Look,
    pub reserve_sign: [[Look; 2]; 3],
    pub icons: ItemIcons,
    pub map_blank: Look,
    pub diagonal: Picture,
}

#[must_use]
pub fn look(word: u16) -> Option<Look> {
    crate::art::cell(word).look()
}

fn looks<const N: usize>(read: Reader<'_>, at: RomAddress) -> Result<[Look; N], Refused> {
    read.word_array::<N>(at)?
        .into_iter()
        .map(look)
        .collect::<Option<Vec<Look>>>()
        .and_then(|looks| looks.try_into().ok())
        .ok_or_else(|| read.refused(Why::Unknown))
}

fn rows<const ACROSS: usize, const DOWN: usize>(
    read: Reader<'_>,
    at: RomAddress,
) -> Result<[[Look; ACROSS]; DOWN], Refused> {
    (0..DOWN)
        .map(|row| {
            let start = read.advance(at, row.wrapping_mul(ACROSS).wrapping_mul(2))?;
            looks(read, start)
        })
        .collect::<Result<Vec<_>, _>>()?
        .try_into()
        .map_err(|_| read.refused(Why::Layout))
}

fn one(read: Reader<'_>, at: RomAddress) -> Result<Look, Refused> {
    let [single] = looks::<1>(read, at)?;
    Ok(single)
}

impl HudPictures {
    pub fn load(rom: Lorom<'_>) -> Result<Self, Refused> {
        let read = Reader::new(rom, "HUD pictures");
        Ok(Self {
            blank: one(read.record("HUD blank"), BLANK)?.picture,
            digits: looks(read.record("HUD digits"), DIGITS)?,
            full_tank: one(read.record("HUD full tank"), FULL_TANK)?,
            empty_tank: one(read.record("HUD empty tank"), EMPTY_TANK)?,
            reserve_sign: rows(read.record("HUD reserve sign"), RESERVE_SIGN)?,
            icons: ItemIcons {
                missiles: rows(read.record("HUD missiles icon"), MISSILES_ICON)?,
                super_missiles: rows(read.record("HUD super missiles icon"), SUPER_MISSILES_ICON)?,
                power_bombs: rows(read.record("HUD power bombs icon"), POWER_BOMBS_ICON)?,
                grapple_beam: rows(read.record("HUD grapple beam icon"), GRAPPLE_BEAM_ICON)?,
                x_ray_scope: rows(read.record("HUD x-ray scope icon"), X_RAY_SCOPE_ICON)?,
            },
            map_blank: one(read.record("HUD map blank"), MAP_BLANK)?,
            diagonal: one(read.record("HUD diagonal"), DIAGONAL)?.picture,
        })
    }
}

#[cfg(test)]
mod tests;
