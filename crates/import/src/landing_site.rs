//! Import the standard graphics reached by the Landing Site loader.

use crate::reader::{Reader, Refused};
use crate::rom::{Lorom, RomAddress};
use data::assets::landing_site::{Fills, Graphics};
use data::dma::BusAddress;

const SPRITES: RomAddress = RomAddress::new(0x9a, 0xd200);

/// Standard BG3 graphics and the ROM portion of the sprite transfer.
///
/// # Errors
/// The invariant graphics ranges must be readable in the supplied image.
pub fn import(rom: Lorom<'_>) -> Result<Graphics, Refused> {
    let read = Reader::new(rom, "Landing Site background tiles");
    let background = read.words(RomAddress::new(0x9a, 0xb200), 0x1000)?;
    let sprites = read
        .record("Landing Site sprite graphics")
        .bytes(SPRITES, 0x2e00)?
        .to_vec();
    Ok(Graphics {
        background,
        sprites,
        sprite_source: BusAddress {
            bank: SPRITES.bank,
            offset: SPRITES.offset,
        },
        sprite_length: 0x4000,
        // Bank $82's gameplay setup fills $7E:4000 with $006F and its first 127 words with
        // $2C0F, and $7E:3000 with $0000: the words' tile numbers.
        fills: Fills {
            top_band: 0x00f,
            first_blank: 0x06f,
            second_blank: 0x000,
        },
    })
}
