use crate::reader::{Reader, Refused};
use crate::rom::{Lorom, RomAddress};
use data::assets::samus::palettes::{Beam, BeamPalette, SamusPalettes, Set};

use enum_map::enum_map;
use types::suit::Suit;

const POWER: RomAddress = RomAddress::new(0x9b, 0x9400);
const VARIA: RomAddress = RomAddress::new(0x9b, 0x9520);
const GRAVITY: RomAddress = RomAddress::new(0x9b, 0x9800);
const HURT: RomAddress = RomAddress::new(0x9b, 0xa380);
const CINEMATIC_GREY: RomAddress = RomAddress::new(0x9b, 0xa3a0);
const BEAM_POINTERS: RomAddress = RomAddress::new(0x90, 0xc3c9);
const BEAM_BITS: [Beam; 4] = [Beam::Wave, Beam::Ice, Beam::Spazer, Beam::Plasma];
const COMBINATIONS: u8 = 12;

fn beam_palette(read: Reader<'_>, bits: u8) -> Result<BeamPalette, Refused> {
    let name = format!("Samus beam palette {bits}");
    let record_reader = read.record(&name);
    let entry = record_reader.advance(BEAM_POINTERS, usize::from(bits) * 2)?;
    let at = RomAddress::new(BEAM_POINTERS.bank, record_reader.word(entry)?);
    Ok(BeamPalette {
        beams: beams(bits),
        palette: record_reader.palette(at)?,
    })
}

pub fn import(rom: Lorom<'_>) -> Result<SamusPalettes, Refused> {
    let read = Reader::new(rom, "Samus beam palettes");
    let beams = (0..COMBINATIONS)
        .map(|bits| beam_palette(read, bits))
        .collect::<Result<Vec<BeamPalette>, Refused>>()?;
    Ok(SamusPalettes {
        suits: enum_map! {
            Suit::Power => read.record("Samus power suit palette").palette(POWER)?,
            Suit::Varia => read.record("Samus varia suit palette").palette(VARIA)?,
            Suit::Gravity => read.record("Samus gravity suit palette").palette(GRAVITY)?,
        },
        hurt: read.record("Samus hurt palette").palette(HURT)?,
        cinematic_grey: read
            .record("Samus cinematic grey palette")
            .palette(CINEMATIC_GREY)?,
        beams,
    })
}

fn beams(bits: u8) -> Set<Beam> {
    let mut on = Set::default();
    for (place, beam) in BEAM_BITS.into_iter().enumerate() {
        if bits >> place & 1 != 0 {
            on.insert(beam);
        } else {
            on.remove(beam);
        }
    }
    on
}

#[cfg(test)]
mod tests;
