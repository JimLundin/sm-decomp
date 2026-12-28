use crate::reader::{Reader, Refused};
use crate::rom::{Lorom, RomAddress};
use data::assets::actors::CeresDoorColours;
use data::assets::art::Colour;

const VISOR_CYCLE: RomAddress = RomAddress::new(0x9b, 0xa3c6);

pub const VISOR_SHADES: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VisorColours(pub [Colour; VISOR_SHADES]);

impl Default for VisorColours {
    fn default() -> Self {
        Self(std::array::repeat(Colour::BLACK))
    }
}

impl VisorColours {
    pub fn load(rom: Lorom<'_>) -> Result<Self, Refused> {
        Reader::new(rom, "Samus visor colours")
            .colours(VISOR_CYCLE)
            .map(Self)
    }
}

const CERES_DOORS_CALM: RomAddress = RomAddress::new(0xa6, 0xf4ee);
const CERES_DOORS_ESCAPE: RomAddress = RomAddress::new(0xa6, 0xf50e);

pub(crate) fn ceres_doors(rom: Lorom<'_>) -> Result<CeresDoorColours, Refused> {
    let read = Reader::new(rom, "Ceres calm door colours");
    Ok(CeresDoorColours {
        calm: read.colours(CERES_DOORS_CALM)?,
        escape: read
            .record("Ceres escape door colours")
            .colours(CERES_DOORS_ESCAPE)?,
    })
}
