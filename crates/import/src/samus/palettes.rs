use crate::reader::{Reader, Refused};
use crate::rom::{Lorom, RomAddress};
use data::assets::samus::palettes::{Beam, BeamPalette, SamusPalettes, Set, Suits};

const POWER: RomAddress = RomAddress::new(0x9b, 0x9400);
const VARIA: RomAddress = RomAddress::new(0x9b, 0x9520);
const GRAVITY: RomAddress = RomAddress::new(0x9b, 0x9800);
const HURT: RomAddress = RomAddress::new(0x9b, 0xa380);
const CINEMATIC_GREY: RomAddress = RomAddress::new(0x9b, 0xa3a0);
const BEAM_POINTERS: RomAddress = RomAddress::new(0x90, 0xc3c9);
const BEAM_BITS: [Beam; 4] = [Beam::Wave, Beam::Ice, Beam::Spazer, Beam::Plasma];
const COMBINATIONS: u8 = 12;

pub fn import(rom: Lorom<'_>) -> Result<SamusPalettes, Refused> {
    let read = Reader::new(rom, "Samus beam palettes");
    let beams = (0..COMBINATIONS)
        .map(|bits| {
            let name = format!("Samus beam palette {bits}");
            let read = read.record(&name);
            let entry = read.advance(BEAM_POINTERS, usize::from(bits) * 2)?;
            let at = RomAddress::new(BEAM_POINTERS.bank, read.word(entry)?);
            Ok(BeamPalette {
                beams: beams(bits),
                palette: read.palette(at)?,
            })
        })
        .collect::<Result<_, Refused>>()?;
    Ok(SamusPalettes {
        suits: Suits {
            power: read.record("Samus power suit palette").palette(POWER)?,
            varia: read.record("Samus varia suit palette").palette(VARIA)?,
            gravity: read.record("Samus gravity suit palette").palette(GRAVITY)?,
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
