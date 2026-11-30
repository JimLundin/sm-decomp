//! The HUD's pictures, by what each one shows.
//!
//! The status bar and the mini-map draw with these. The colour sets they are drawn in are the
//! HUD's rules, not content, so a look here is a picture and its flips only. The blank and the
//! diagonal are pictures alone: the HUD tests the blank unflipped and the diagonal by its number.

use data::assets::start::{Look, Picture};

use crate::reader::{Reader, Refused, Why};
use crate::rom::{Lorom, RomAddress};

// The blank's word, which the highlight compares the icon's top-left cell with: the immediate of
// `CMP #$2C0F` at $80:9CF9.
const BLANK: RomAddress = RomAddress::new(0x80, 0x9CFA);
// The digits' table, digit 0 first ($80:9DBF; $80:9DD3 is the same table again).
const DIGITS: RomAddress = RomAddress::new(0x80, 0x9DBF);
// The tanks' words: the immediates of `LDX #$2831` at $80:9BDC and `LDX #$3430` at $80:9BD3.
const FULL_TANK: RomAddress = RomAddress::new(0x80, 0x9BDD);
const EMPTY_TANK: RomAddress = RomAddress::new(0x80, 0x9BD4);
// The reserve sign, lit ($80:998B); the dim one at $80:9997 shows the same looks.
const RESERVE_SIGN: RomAddress = RomAddress::new(0x80, 0x998B);
// The icons: the missiles' three by two, then two by two for each other item.
const MISSILES_ICON: RomAddress = RomAddress::new(0x80, 0x99A3);
const SUPER_MISSILES_ICON: RomAddress = RomAddress::new(0x80, 0x99AF);
const POWER_BOMBS_ICON: RomAddress = RomAddress::new(0x80, 0x99B7);
const GRAPPLE_BEAM_ICON: RomAddress = RomAddress::new(0x80, 0x99BF);
const X_RAY_SCOPE_ICON: RomAddress = RomAddress::new(0x80, 0x99C7);
// The mini-map's blank: the immediate of `LDA #$001F` at $90:AAAE.
const MAP_BLANK: RomAddress = RomAddress::new(0x90, 0xAAAF);
// The diagonal the mini-map tests her cell for: the immediate of `CMP #$0028` at $90:AB00.
const DIAGONAL: RomAddress = RomAddress::new(0x90, 0xAB01);

/// An item's icon: its rows top first, each left to right.
pub type Icon<const ACROSS: usize> = [[Look; ACROSS]; 2];

/// The five items' icons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemIcons {
    /// The missiles', three across.
    pub missiles: Icon<3>,
    /// The super missiles'.
    pub super_missiles: Icon<2>,
    /// The power bombs'.
    pub power_bombs: Icon<2>,
    /// The grapple beam's.
    pub grapple_beam: Icon<2>,
    /// The x-ray scope's.
    pub x_ray_scope: Icon<2>,
}

/// The HUD's pictures by what each shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HudPictures {
    /// The blank a cell shows where nothing is drawn.
    pub blank: Picture,
    /// The digits, 0 first.
    pub digits: [Look; 10],
    /// A full energy tank.
    pub full_tank: Look,
    /// An empty energy tank.
    pub empty_tank: Look,
    /// The reserve sign (AUTO): three rows top first, two across.
    pub reserve_sign: [[Look; 2]; 3],
    /// The items' icons.
    pub icons: ItemIcons,
    /// A mini-map cell that shows nothing of the map.
    pub map_blank: Look,
    /// The map's diagonal, which also explores the cell above her.
    pub diagonal: Picture,
}

/// The look of a tilemap word: its ten bits of picture, which always name one, and its flips.
#[must_use]
pub fn look(word: u16) -> Option<Look> {
    crate::art::cell(word).look()
}

/// The `N` looks of the words at `at`; every word read has its look.
fn looks<const N: usize>(read: Reader<'_>, at: RomAddress) -> Result<[Look; N], Refused> {
    read.word_array::<N>(at)?
        .into_iter()
        .map(look)
        .collect::<Option<Vec<Look>>>()
        .and_then(|looks| looks.try_into().ok())
        .ok_or_else(|| read.refused(Why::Unknown))
}

/// A table of `DOWN` rows of `ACROSS` looks at `at`, the top row first.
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

/// The one look of the word at `at`.
fn one(read: Reader<'_>, at: RomAddress) -> Result<Look, Refused> {
    let [single] = looks::<1>(read, at)?;
    Ok(single)
}

impl HudPictures {
    /// The HUD's pictures from the ROM.
    ///
    /// # Errors
    ///
    /// [`Refused`] when a table is outside the image.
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
