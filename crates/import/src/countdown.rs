use crate::reader::{Reader, Refused, Why};
use crate::rom::{Lorom, RomAddress};
use data::assets::art::Cell;
use data::assets::countdown::Figures;
use data::spritemap::Spritemap;

pub fn import(rom: Lorom<'_>) -> Result<Figures, Refused> {
    let read = Reader::new(rom, "countdown frame");
    let frame = read.spritemap(RomAddress::new(0x80, 0xa060))?;
    let table = read.record("countdown digit pointers");
    let pointers = table.word_array::<10>(RomAddress::new(0x80, 0x9fd4))?;
    let digits = pointers
        .into_iter()
        .enumerate()
        .map(|(index, pointer)| digit(table, index, pointer))
        .collect::<Result<Vec<Spritemap>, Refused>>()?
        .try_into()
        .map_err(|_| table.refused(Why::Layout))?;
    Ok(Figures { frame, digits })
}

fn digit(table: Reader<'_>, index: usize, pointer: u16) -> Result<Spritemap, Refused> {
    let name = format!("countdown digit {index}");
    table
        .record(&name)
        .spritemap(RomAddress::new(0x80, pointer))
}

pub fn shaft_effects(rom: Lorom<'_>) -> Result<Vec<Cell>, Refused> {
    Reader::new(rom, "escape shaft effects tilemap").cells(
        RomAddress::new(0x8a, 0xb279),
        data::assets::shaft::EFFECT_CELLS,
    )
}
