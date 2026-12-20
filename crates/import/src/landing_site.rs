use crate::reader::{Depth, Reader, Refused};
use crate::rom::{Lorom, RomAddress};
use data::assets::landing_site::{BACKGROUND_TILES, Fills, Graphics, OBJECT_TILES};

const SPRITES: RomAddress = RomAddress::new(0x9a, 0xd200);

pub fn import(rom: Lorom<'_>) -> Result<Graphics, Refused> {
    let read = Reader::new(rom, "Landing Site background tiles");
    let background = read.sheet(RomAddress::new(0x9a, 0xb200), Depth::Two, BACKGROUND_TILES)?;
    let sprites =
        read.record("Landing Site sprite graphics")
            .sheet(SPRITES, Depth::Four, OBJECT_TILES)?;
    Ok(Graphics {
        background,
        sprites,
        fills: Fills {
            top_band: 0x00f,
            first_blank: 0x06f,
            second_blank: 0x000,
        },
    })
}
