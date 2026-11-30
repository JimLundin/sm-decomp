//! Her palettes from the ROM: her suit's by suit, her hurt pulse's two, and her shots' for each
//! combination of the four beams that colour them.
//!
//! Her shots' palettes are a table of pointers indexed by the beams switched on as bits, wave
//! first, then ice, spazer and plasma; no combination with both the spazer and the plasma
//! beam has an entry.

use crate::reader::{Reader, Refused};
use crate::rom::{Lorom, RomAddress};
use data::assets::samus::palettes::{Beam, BeamPalette, SamusPalettes, Set, Suits};

/// Her suits' palettes.
const POWER: RomAddress = RomAddress::new(0x9b, 0x9400);
const VARIA: RomAddress = RomAddress::new(0x9b, 0x9520);
const GRAVITY: RomAddress = RomAddress::new(0x9b, 0x9800);
/// Her hurt pulse's colours, and the grey standing for her suit's in a cinematic: in her suits'
/// bank, where the routine that copies them reads.
const HURT: RomAddress = RomAddress::new(0x9b, 0xa380);
const CINEMATIC_GREY: RomAddress = RomAddress::new(0x9b, 0xa3a0);
/// Her shots' palette pointers, a word per combination, into their own bank.
const BEAM_POINTERS: RomAddress = RomAddress::new(0x90, 0xc3c9);
/// The beams a combination's bits stand for, lowest first.
const BEAM_BITS: [Beam; 4] = [Beam::Wave, Beam::Ice, Beam::Spazer, Beam::Plasma];
/// The combinations the table has entries for.
const COMBINATIONS: u8 = 12;

/// Her palettes from `rom`.
///
/// # Errors
///
/// [`Refused`] when a palette or the pointer table is outside the image.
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

/// The beams a combination's bits switch on.
fn beams(bits: u8) -> Set<Beam> {
    let mut on = Set::default();
    for (place, beam) in BEAM_BITS.into_iter().enumerate() {
        on[beam] = bits >> place & 1 != 0;
    }
    on
}

#[cfg(test)]
mod tests;

// ROM sources for the data above, kept out of the public docs (the original's bank and RAM
// addresses): bank $91 log, load Samus suit target palette `$91:DEE6`: gravity `$9B:9800`,
// else varia `$9B:9520`, else power `$9B:9400`, to target sprite palette 4 (`$7E:C380`).
// Bank $90 log, update beam tiles and palette `$90:AC8D`, load beam palette `$90:ACCD`: the
// pointers `$90:C3C9` indexed by `([equipped beams] & FFFh) * 2`, 20h bytes to sprite
// palette 6 (`$7E:C1C0`), which `$82:E139` copies to target sprite palette 6.
// Bank $91 log, Samus palette handling `$91:D8A5`: the hurt flash's colours `#$A380` and, in a
// cinematic, the intro's grey `#$A3A0`, each passed to `$91:DD5B`, which sets the data bank to
// $9B and copies 20h bytes from `$9B:A380` or `$9B:A3A0` to sprite palette 4 (`$7E:C180`).
