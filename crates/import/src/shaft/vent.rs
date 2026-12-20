use crate::figure::ContactFamily;
use crate::reader::{Place, Reader, Refused, Why};
use crate::rom::Lorom;
use actors::vent::figures::VentFigures;
use actors::vent::puff::{PUFF_FIGURES, VentFacing};
use data::spritemap::SpriteFigure;
use enum_map::enum_map;

const BANK: u8 = 0xa6;
const FIGURE_BYTES: usize = 10;

pub fn import(rom: Lorom<'_>) -> Result<VentFigures, Refused> {
    let read = Reader::new(rom, "shaft vent figures");
    let mut initial = ContactFamily::default();
    let placed = figure(read, Place::new(0xa0, 0x804f), &mut initial)?;
    let mut puffs = ContactFamily::default();
    let mut direction = |start| {
        let first = Place::new(BANK, start);
        let mut figures = [const { SpriteFigure::EMPTY }; PUFF_FIGURES];
        for (index, slot) in figures.iter_mut().enumerate() {
            *slot = figure(
                read,
                read.advance(first, index.saturating_mul(FIGURE_BYTES))?,
                &mut puffs,
            )?;
        }
        Ok::<_, Refused>(figures)
    };
    let figures = enum_map! {
        VentFacing::Up => direction(0xf142)?,
        VentFacing::Left => direction(0xf188)?,
        VentFacing::Down => direction(0xf1ce)?,
        VentFacing::Right => direction(0xf214)?,
    };
    Ok(VentFigures {
        placed,
        placed_reactions: initial.reactions,
        puffs: figures,
        puff_reactions: puffs.reactions,
    })
}

fn figure(
    read: Reader<'_>,
    at: Place,
    family: &mut ContactFamily,
) -> Result<SpriteFigure, Refused> {
    if read.byte(at)? != 1 {
        return Err(read.refused(Why::Layout));
    }
    let (offset, figure) = family.part(read, at, 0)?;
    if offset.x != 0 || offset.y != 0 {
        return Err(read.refused(Why::Layout));
    }
    Ok(figure)
}
