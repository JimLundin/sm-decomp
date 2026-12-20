use crate::figure::ContactFamily;
use crate::frames::FrameList;
use crate::reader::{Place, Reader, Refused, Why};
use crate::rom::Lorom;
use actors::population::rules::Rules;
use actors::vent::VentContent;
use actors::vent::figures::VentFigures;
use actors::vent::program::{VentPrograms, VentShow};
use actors::vent::puff::{PUFF_FIGURES, PuffFigure, VentFacing};
use data::spritemap::SpriteFigure;
use enum_map::enum_map;
use types::program::Frames;

const BANK: u8 = 0xa6;
const FIGURE_BYTES: usize = 10;
const LIST_TABLE: Place = Place::new(BANK, 0xeff5);
const ACTOR_TABLE: Place = Place::new(BANK, 0xf001);
const PLACED: Place = Place::new(0xa0, 0x804f);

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
        return Err(read.refused(Why::Layout));
    }
    Ok(VentPrograms::new(enum_map! {
        VentFacing::Up => visible(read, up, VentFacing::Up)?,
        VentFacing::Left => visible(read, left, VentFacing::Left)?,
        VentFacing::Down => visible(read, down, VentFacing::Down)?,
        VentFacing::Right => visible(read, right, VentFacing::Right)?,
    }))
}

fn visible(
    read: Reader<'_>,
    start: u16,
    facing: VentFacing,
) -> Result<[VentShow; PUFF_FIGURES], Refused> {
    let at = Place::new(BANK, start);
    let first_picture = read.advance(at, 0x14)?.offset;
    let rest = read.advance(at, 0x0c)?.offset;
    let hidden_look = picture_start(facing);
    let hidden_hold = u16::from(Rules::default().steam_rest.get());
    let mut list = FrameList::new(read, at, 0, BANK);
    list.expect_words([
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
    ])?;
    let mut shows = [VentShow {
        figure: PuffFigure::FIRST,
        hold: Frames::ONE,
    }; PUFF_FIGURES];
    for show in &mut shows {
        let frame = list.frame()?;
        let index = frame
            .picture
            .offset
            .checked_sub(hidden_look)
            .map(usize::from)
            .filter(|delta| delta % FIGURE_BYTES == 0)
            .map(|delta| delta / FIGURE_BYTES);
        let figure = index
            .and_then(|index| u8::try_from(index.saturating_add(1)).ok())
            .and_then(PuffFigure::new)
            .ok_or_else(|| read.refused(Why::Unknown))?;
        *show = VentShow {
            figure,
            hold: frame.frames(read)?,
        };
    }
    list.expect_words([0x80ed, rest])?;
    Ok(shows)
}

pub(super) fn figures(rom: Lorom<'_>) -> Result<VentFigures, Refused> {
    let read = Reader::new(rom, "shaft vent figures");
    let mut initial = ContactFamily::default();
    let placed = figure(read, PLACED, &mut initial)?;
    let mut puffs = ContactFamily::default();
    let mut direction = |facing| {
        let first = Place::new(BANK, picture_start(facing));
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
        VentFacing::Up => direction(VentFacing::Up)?,
        VentFacing::Left => direction(VentFacing::Left)?,
        VentFacing::Down => direction(VentFacing::Down)?,
        VentFacing::Right => direction(VentFacing::Right)?,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rom::{Rom, write_test_words};

    #[test]
    fn a_visible_vent_row_cannot_select_another_facings_art() {
        let mut image = vec![0; Rom::SIZE];
        let start = 0xf04d;
        let at = Place::new(BANK, start);
        let figure = picture_start(VentFacing::Up);
        let mut words = vec![
            0xf11d,
            1,
            figure,
            0xf127,
            start,
            start + 0x14,
            0xf11d,
            u16::from(Rules::default().steam_rest.get()),
            figure,
            0xf135,
        ];
        for _ in 0..PUFF_FIGURES {
            words.extend([17, figure]);
        }
        words.extend([0x80ed, start + 0xc]);
        write_test_words(&mut image, at, &words);
        let read = Reader::new(Lorom::new(&image), "test steam");
        let shows = visible(read, start, VentFacing::Up).unwrap();
        assert_eq!(shows[0].hold, Frames::of::<17>());

        write_test_words(
            &mut image,
            at.advance(0x16).unwrap(),
            &[picture_start(VentFacing::Left)],
        );
        let read = Reader::new(Lorom::new(&image), "test steam");
        assert_eq!(
            visible(read, start, VentFacing::Up).unwrap_err().why,
            Why::Unknown
        );
    }
}
