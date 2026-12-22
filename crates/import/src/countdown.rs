use crate::reader::{Reader, Refused};
use crate::rom::{Lorom, RomAddress};
use data::assets::art::Cell;
use data::assets::countdown::Figures;
use data::spritemap::Spritemap;

pub fn import(rom: Lorom<'_>) -> Result<Figures, Refused> {
    let read = Reader::new(rom, "countdown frame");
    let frame = read.spritemap(RomAddress::new(0x80, 0xa060))?;
    let table = read.record("countdown digit pointers");
    let pointers = table.word_array::<10>(RomAddress::new(0x80, 0x9fd4))?;
    let mut digits = std::array::from_fn(|_| Spritemap::default());
    for (index, (digit, pointer)) in digits.iter_mut().zip(pointers).enumerate() {
        let name = format!("countdown digit {index}");
        *digit = table
            .record(&name)
            .spritemap(RomAddress::new(0x80, pointer))?;
    }
    Ok(Figures { frame, digits })
}

pub fn shaft_effects(rom: Lorom<'_>) -> Result<Vec<Cell>, Refused> {
    Reader::new(rom, "escape shaft effects tilemap").cells(
        RomAddress::new(0x8a, 0xb279),
        data::assets::shaft::EFFECT_CELLS,
    )
}
