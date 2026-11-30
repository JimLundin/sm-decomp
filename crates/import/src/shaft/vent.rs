//! Read the steam vent figures from the shared mounted and ordinary puff art.

use crate::reader::{Reader, Refused};
use crate::rom::{Lorom, RomAddress};
use data::assets::shaft::VentPictures;
use data::spritemap::Spritemap;

const BANK: u8 = 0xa6;
const FIGURE_BYTES: usize = 10;
const SPRITEMAP_POINTER: usize = 6;

/// Read the sprite maps of the seven puff figures in all four directions.
///
/// # Errors
/// A descriptor or its referenced sprite map is outside the image.
pub fn import(rom: Lorom<'_>) -> Result<VentPictures, Refused> {
    let read = Reader::new(rom, "shaft vent figures");
    Ok(VentPictures {
        up: direction(read.record("shaft vent up"), 0xf142)?,
        left: direction(read.record("shaft vent left"), 0xf188)?,
        down: direction(read.record("shaft vent down"), 0xf1ce)?,
        right: direction(read.record("shaft vent right"), 0xf214)?,
    })
}

fn direction(read: Reader<'_>, start: u16) -> Result<[Spritemap; VentPictures::FIGURES], Refused> {
    let first = RomAddress::new(BANK, start);
    let mut figures = [const {
        Spritemap {
            entries: Vec::new(),
        }
    }; VentPictures::FIGURES];
    for (figure, map) in figures.iter_mut().enumerate() {
        let offset = figure
            .wrapping_mul(FIGURE_BYTES)
            .wrapping_add(SPRITEMAP_POINTER);
        let pointer = read.word(read.advance(first, offset)?)?;
        *map = read.spritemap(RomAddress::new(BANK, pointer))?;
    }
    Ok(figures)
}
