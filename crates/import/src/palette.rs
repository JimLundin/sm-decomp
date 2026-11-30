//! Samus's palette tables, and the Ceres doors' two colour sets.

use crate::reader::{Reader, Refused};
use crate::rom::{Lorom, RomAddress};
use data::assets::actors::CeresDoorColours;
use data::assets::art::Colour;

/// The visor's cycle: the last three of the
/// table's six colours, after the x-ray beam's widening three.
const VISOR_CYCLE: RomAddress = RomAddress::new(0x9b, 0xa3c6);

/// Colours in the visor's cycle.
pub const VISOR_SHADES: usize = 3;

/// The visor's colours in rooms whose colour math adds the backdrop, in the order the cycle
/// shows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VisorColours(pub [Colour; VISOR_SHADES]);

impl Default for VisorColours {
    fn default() -> Self {
        Self([Colour::BLACK; VISOR_SHADES])
    }
}

impl VisorColours {
    /// The cycle's colours from the ROM.
    ///
    /// # Errors
    ///
    /// [`Refused`] when the table is outside the image.
    pub fn load(rom: Lorom<'_>) -> Result<Self, Refused> {
        Reader::new(rom, "Samus visor colours")
            .colours(VISOR_CYCLE)
            .map(Self)
    }
}

/// The Ceres doors' calm colour set, and the escape set right after it.
const CERES_DOORS_CALM: RomAddress = RomAddress::new(0xa6, 0xf4ee);
const CERES_DOORS_ESCAPE: RomAddress = RomAddress::new(0xa6, 0xf50e);

/// The two colour sets the Ceres doors' palette takes when a room places them.
pub(crate) fn ceres_doors(rom: Lorom<'_>) -> Result<CeresDoorColours, Refused> {
    let read = Reader::new(rom, "Ceres calm door colours");
    Ok(CeresDoorColours {
        calm: read.colours(CERES_DOORS_CALM)?,
        escape: read
            .record("Ceres escape door colours")
            .colours(CERES_DOORS_ESCAPE)?,
    })
}

// ROM sources for the data above, kept out of the public docs (the original's bank and
// RAM addresses, as the decoders use them):
// Samus's palette tables (bank $9B log, <https://patrickjohnston.org/bank/9B>).
// The visor's cycle (bank $9B log, the visor colours `$9B:A3C0`): the last three of the
// shows them (bank $91 log, handle visor palette `$91:D83F`).
// The Ceres doors' colour sets (bank $A6 log, the door's initialisation `$A6:F6F7`, loaded
// into target sprite palette 7 by `$A9:D2F6`): `$A6:F4EE` calm, `$A6:F50E` from the getaway on.
