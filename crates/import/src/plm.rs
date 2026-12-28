use crate::reader::{Reader, Refused, Why};
use crate::rom::{Lorom, RomAddress};
use data::level::ScrollArea;
use data::plm::{
    DOWN_EXTENSION, Extension, ItemPlm, LEFT_EXTENSION, MORPH_BALL, PlmEntry, PlmKind,
    PlmPopulation, RIGHT_EXTENSION, SCROLL, ScrollChange, ScrollChangesId, UP_EXTENSION,
};

const ROOM_BANK: u8 = 0x8f;
const END_OF_CHANGES: u8 = 0x80;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScrollLists(pub Vec<RomAddress>);

impl ScrollLists {
    #[must_use]
    pub fn id(&self, at: RomAddress) -> Option<ScrollChangesId> {
        self.0
            .iter()
            .position(|&known| known == at)
            .and_then(|index| u16::try_from(index).ok())
            .map(ScrollChangesId)
    }

    fn next_index(&self) -> Option<u16> {
        u16::try_from(self.0.len()).ok()
    }
}

fn scroll_changes(read: Reader<'_>, at: RomAddress) -> Result<Vec<ScrollChange>, Refused> {
    let mut changes = Vec::new();
    let mut cursor = at;
    loop {
        let screen = read.byte(cursor)?;
        let after_screen = read.advance(cursor, 1)?;
        if screen & END_OF_CHANGES != 0 {
            return Ok(changes);
        }
        let value = read.byte(after_screen)?;
        changes.push(ScrollChange {
            screen,
            area: ScrollArea::from(value),
        });
        cursor = read.advance(after_screen, 1)?;
    }
}

#[derive(Default)]
pub(crate) struct DecodedPopulation {
    pub(crate) plms: PlmPopulation,
    pub(crate) scroll_lists: ScrollLists,
}

pub(crate) fn population(rom: Lorom<'_>, at: RomAddress) -> Result<DecodedPopulation, Refused> {
    let read = Reader::new(rom, "PLM population");
    let mut decoded = DecodedPopulation::default();
    let mut cursor = at;
    loop {
        let id = read.word(cursor)?;
        let after_id = read.advance(cursor, 2)?;
        if id == 0 {
            return Ok(decoded);
        }
        let [x, y, argument_low, argument_high] = read.array(after_id)?;
        let next = read.advance(after_id, 4)?;
        let argument = u16::from_le_bytes([argument_low, argument_high]);
        let kind = match id {
            SCROLL => PlmKind::Scroll(scroll_list(read, &mut decoded, argument)?),
            RIGHT_EXTENSION => PlmKind::Extension(Extension::Right),
            LEFT_EXTENSION => PlmKind::Extension(Extension::Left),
            DOWN_EXTENSION => PlmKind::Extension(Extension::Down),
            UP_EXTENSION => PlmKind::Extension(Extension::Up),
            MORPH_BALL => PlmKind::Item(ItemPlm::MorphBall, argument),
            unknown => PlmKind::Unmodelled {
                id: unknown,
                argument,
            },
        };
        decoded.plms.entries.push(PlmEntry { kind, x, y });
        cursor = next;
    }
}

fn scroll_list(
    read: Reader<'_>,
    DecodedPopulation { plms, scroll_lists }: &mut DecodedPopulation,
    argument: u16,
) -> Result<ScrollChangesId, Refused> {
    let at = RomAddress::new(ROOM_BANK, argument);
    if let Some(known) = scroll_lists.id(at) {
        return Ok(known);
    }
    let index = scroll_lists
        .next_index()
        .ok_or_else(|| read.refused(Why::Range))?;
    plms.scroll_changes
        .push(scroll_changes(read.record("scroll changes"), at)?);
    scroll_lists.0.push(at);
    Ok(ScrollChangesId(index))
}

#[cfg(test)]
mod tests;
