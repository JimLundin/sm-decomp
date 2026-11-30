//! Import the shaft's two finite enemy-projectile clips as ordinary sprite pictures.

use crate::frames::{FrameList, SheetBuilder};
use crate::reader::{Place, Reader, Refused, Why};
use crate::rom::Lorom;
use data::assets::room_effects::{Picture, ShaftBurst};

const SMALL_EXPLOSION: Place = Place::new(0x86, 0xe138);
const SMOKE: Place = Place::new(0x86, 0xe1ea);
const SPRITEMAP_BANK: u8 = 0x8d;
const DELETE: u16 = 0x8154;

/// Read both fixed clips from the authenticated release's `LoROM` view.
///
/// # Errors
/// Refuses out-of-bounds content, invalid durations or pictures, and a clip
/// that does not terminate after its last picture.
pub fn shaft_burst(rom: Lorom<'_>) -> Result<ShaftBurst, Refused> {
    let read = Reader::new(rom, "shaft smoke");
    let mut sheet = SheetBuilder::new(read);
    Ok(ShaftBurst {
        smoke: finite_clip(read, SMOKE, &mut sheet)?,
        small_explosion: finite_clip(
            read.record("shaft small explosion"),
            SMALL_EXPLOSION,
            &mut sheet,
        )?,
    })
}

fn finite_clip<const N: usize>(
    read: Reader<'_>,
    start: Place,
    sheet: &mut SheetBuilder<'_>,
) -> Result<[Picture; N], Refused> {
    let mut list = FrameList::new(read, start, 0, SPRITEMAP_BANK);
    let pictures = (0..N)
        .map(|_| {
            let frame = list.frame()?;
            let hold = frame.duration(read)?;
            let id = sheet.drawing(frame.picture, read.name())?;
            let sprites = sheet
                .get(id)
                .ok_or_else(|| read.refused(Why::Unknown))?
                .clone();
            Ok(Picture { hold, sprites })
        })
        .collect::<Result<Vec<_>, _>>()?;
    if read.word(list.place())? != DELETE {
        return Err(read.refused(Why::Layout));
    }
    pictures.try_into().map_err(|_| read.refused(Why::Layout))
}

#[cfg(test)]
mod tests;
