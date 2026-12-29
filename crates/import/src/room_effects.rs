use crate::frames::{FrameList, SheetBuilder};
use crate::reader::{Place, Reader, Refused, Why};
use crate::rom::Lorom;
use data::assets::room_effects::{Picture, ShaftBurst};

const SMALL_EXPLOSION: Place = Place::new(0x86, 0xe138);
const SMOKE: Place = Place::new(0x86, 0xe1ea);
const SPRITEMAP_BANK: u8 = 0x8d;
const DELETE: u16 = 0x8154;

pub fn shaft_burst(rom: Lorom<'_>) -> Result<ShaftBurst, Refused> {
    let read = Reader::new(rom, "shaft smoke");
    let mut sheet = SheetBuilder::default();
    Ok(ShaftBurst {
        smoke: finite_clip(read, SMOKE, &mut sheet)?,
        small_explosion: finite_clip(
            read.record("shaft small explosion"),
            SMALL_EXPLOSION,
            &mut sheet,
        )?,
    })
}

fn picture(
    read: Reader<'_>,
    list: &mut FrameList,
    sheet: &mut SheetBuilder,
) -> Result<Picture, Refused> {
    let frame = list.frame(read)?;
    let hold = frame.duration(read)?;
    let id = sheet.drawing(read, frame.picture)?;
    let sprites = sheet
        .get(id)
        .ok_or_else(|| read.refused(Why::Unknown))?
        .clone();
    Ok(Picture { hold, sprites })
}

fn finite_clip<const N: usize>(
    read: Reader<'_>,
    start: Place,
    sheet: &mut SheetBuilder,
) -> Result<[Picture; N], Refused> {
    let mut list = FrameList::new(start, 0, SPRITEMAP_BANK);
    let pictures = (0..N)
        .map(|_| picture(read, &mut list, sheet))
        .collect::<Result<Vec<Picture>, Refused>>()?;
    match read.word(list.place())? {
        DELETE => pictures.try_into().map_err(|_| read.refused(Why::Layout)),
        _ => Err(read.refused(Why::Layout)),
    }
}

#[cfg(test)]
mod tests;
