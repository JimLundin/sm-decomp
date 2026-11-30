//! Import the Zebes flashback encounter's named sprite clips and normal boss colours.

use crate::frames::SheetBuilder;
use crate::reader::{Place, Reader, Refused, Why};
use crate::rom::Lorom;
use data::assets::flashback::{RowColours, Scene};
use data::spritemap::Spritemap;

const ART_BANK: u8 = 0x8c;
const BRAIN: [u16; 3] = [0x8c00, 0x8c2f, 0x8c5e];
const RING: [u16; 3] = [0x8c8d, 0x8ca3, 0x8cb9];
const SMALL: [u16; 6] = [0x97f7, 0x97fe, 0x9805, 0x981b, 0x9831, 0x9847];
const LARGE: [u16; 6] = [0x985d, 0x9864, 0x987a, 0x9890, 0x98a6, 0x98bc];
const NORMAL_BOSS: u16 = 0xe5c9;

/// Read the encounter's art as named clips.
///
/// # Errors
/// Invalid or incomplete maps and colours are refused.
pub fn load(rom: Lorom<'_>) -> Result<Scene, Refused> {
    let read = Reader::new(rom, "flashback boss palette");
    let colours = read.colours(Place::new(ART_BANK, NORMAL_BOSS))?;
    let mut sheet = SheetBuilder::new(read);
    Ok(Scene {
        brain: clip(read.record("flashback brain"), BRAIN, &mut sheet)?,
        ring: clip(read.record("flashback ring"), RING, &mut sheet)?,
        small_burst: clip(read.record("flashback small burst"), SMALL, &mut sheet)?,
        large_burst: clip(read.record("flashback large burst"), LARGE, &mut sheet)?,
        normal_boss: RowColours(colours),
    })
}

fn clip<const N: usize>(
    read: Reader<'_>,
    pictures: [u16; N],
    sheet: &mut SheetBuilder<'_>,
) -> Result<[Spritemap; N], Refused> {
    let mut maps = std::array::from_fn(|_| Spritemap::default());
    for (map, at) in maps.iter_mut().zip(pictures) {
        let id = sheet.drawing(Place::new(ART_BANK, at), read.name())?;
        *map = sheet
            .get(id)
            .ok_or_else(|| read.refused(Why::Unknown))?
            .clone();
    }
    Ok(maps)
}
