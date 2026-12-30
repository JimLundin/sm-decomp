use crate::figure::ContactFamily;
use crate::frames::FrameList;
use crate::reader::{Reader, Refused, RomAddress, Why};
use crate::rom::Lorom;
use actors::population::rules::Rules;
use actors::vent::VentContent;
use actors::vent::figures::VentFigures;
use actors::vent::program::{VentPrograms, VentShow};
use actors::vent::puff::{PUFF_FIGURES, PuffFigure, VentFacing};
use data::spritemap::SpriteFigure;
use enum_map::EnumMap;

const BANK: u8 = 0xa6;
const FIGURE_BYTES: usize = 10;
const LIST_TABLE: RomAddress = RomAddress::new(BANK, 0xeff5);
const ACTOR_TABLE: RomAddress = RomAddress::new(BANK, 0xf001);
const PLACED: RomAddress = RomAddress::new(0xa0, 0x804f);

const fn picture_start(facing: VentFacing) -> u16 {
    match facing {
        VentFacing::Up => 0xf142,
        VentFacing::Left => 0xf188,
        VentFacing::Down => 0xf1ce,
        VentFacing::Right => 0xf214,
    }
}

pub fn import(rom: Lorom<'_>) -> Result<VentContent, Refused> {
    Ok(VentContent {
        programs: programs(rom)?,
        figures: figures(rom)?,
    })
}

fn programs(rom: Lorom<'_>) -> Result<VentPrograms, Refused> {
    let read = Reader::new(rom, "Ceres steam vent programs");
    let [up, left, down, right, mount_left, mount_right] = read.word_array(LIST_TABLE)?;
    if [up, left, down, right] != [0xf04d, 0xf081, 0xf0b5, 0xf0e9]
        || [mount_left, mount_right] != [left, right]
        || read.word_array(ACTOR_TABLE)? != [0xeff4, 0xeff4, 0xeff4, 0xeff4, 0xf019, 0xf019]
    {
        Err(read.refused(Why::Layout))
    } else {
        let facing_down = visible(read, down, VentFacing::Down)?;
        let facing_left = visible(read, left, VentFacing::Left)?;
        let facing_right = visible(read, right, VentFacing::Right)?;
        let facing_up = visible(read, up, VentFacing::Up)?;
        Ok(VentPrograms::new(EnumMap::from_array([
            facing_down,
            facing_left,
            facing_right,
            facing_up,
        ])))
    }
}

fn visible(
    read: Reader<'_>,
    start: u16,
    facing: VentFacing,
) -> Result<[VentShow; PUFF_FIGURES], Refused> {
    let at = RomAddress::new(BANK, start);
    let first_picture = read.advance(at, 0x14)?.offset;
    let rest = read.advance(at, 0x0c)?.offset;
    let hidden_look = picture_start(facing);
    let hidden_hold = u16::from(Rules::default().steam_rest.get());
    let mut list = FrameList::new(at, 0, BANK);
    list.expect_words(
        read,
        [
            0xf11d,
            1,
            hidden_look,
            0xf127,
            start,
            first_picture,
            0xf11d,
            hidden_hold,
            hidden_look,
            0xf135,
        ],
    )?;
    let rows = (0..PUFF_FIGURES)
        .map(|_| vent_show(read, &mut list, hidden_look))
        .collect::<Result<Vec<VentShow>, Refused>>()?;
    let shows: [VentShow; PUFF_FIGURES] = rows.try_into().map_err(|_| read.refused(Why::Layout))?;
    list.expect_words(read, [0x80ed, rest])?;
    Ok(shows)
}

fn vent_show(
    read: Reader<'_>,
    list: &mut FrameList,
    hidden_look: u16,
) -> Result<VentShow, Refused> {
    let frame = list.frame(read)?;
    let index = frame
        .picture
        .offset
        .checked_sub(hidden_look)
        .map(usize::from)
        .filter(|delta| delta % FIGURE_BYTES == 0)
        .map(|delta| delta / FIGURE_BYTES);
    let figure = index
        .and_then(|position| u8::try_from(position.saturating_add(1)).ok())
        .and_then(PuffFigure::new)
        .ok_or_else(|| read.refused(Why::Unknown))?;
    Ok(VentShow {
        figure,
        hold: frame.frames(read)?,
    })
}

fn puff_figure(
    read: Reader<'_>,
    first: RomAddress,
    index: usize,
    puffs: &mut ContactFamily,
) -> Result<SpriteFigure, Refused> {
    figure(
        read,
        read.advance(first, index.saturating_mul(FIGURE_BYTES))?,
        puffs,
    )
}

fn puff_figures(
    read: Reader<'_>,
    facing: VentFacing,
    puffs: &mut ContactFamily,
) -> Result<[SpriteFigure; PUFF_FIGURES], Refused> {
    let first = RomAddress::new(BANK, picture_start(facing));
    let figures = (0..PUFF_FIGURES)
        .map(|index| puff_figure(read, first, index, puffs))
        .collect::<Result<Vec<SpriteFigure>, Refused>>()?;
    figures.try_into().map_err(|_| read.refused(Why::Layout))
}

pub(super) fn figures(rom: Lorom<'_>) -> Result<VentFigures, Refused> {
    let read = Reader::new(rom, "shaft vent figures");
    let mut initial = ContactFamily::default();
    let placed = figure(read, PLACED, &mut initial)?;
    let mut puffs = ContactFamily::default();
    let figures = EnumMap::try_from_fn(|facing| puff_figures(read, facing, &mut puffs))?;
    Ok(VentFigures {
        placed,
        placed_reactions: initial.reactions,
        puffs: figures,
        puff_reactions: puffs.reactions,
    })
}

fn figure(
    read: Reader<'_>,
    at: RomAddress,
    family: &mut ContactFamily,
) -> Result<SpriteFigure, Refused> {
    if read.byte(at)? == 1 {
        Ok(())
    } else {
        Err(read.refused(Why::Layout))
    }?;
    let crate::figure::PlacedFigure { offset, figure } = family.part(read, at, 0)?;
    if offset.x != 0 || offset.y != 0 {
        Err(read.refused(Why::Layout))
    } else {
        Ok(figure)
    }
}

#[cfg(test)]
mod tests;
