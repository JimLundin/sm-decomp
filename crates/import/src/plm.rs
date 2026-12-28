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

    fn push(&mut self, at: RomAddress) {
        self.0.push(at);
    }
}

struct ChangeWalk {
    cursor: RomAddress,
}

impl ChangeWalk {
    fn next_change(&mut self, read: Reader<'_>) -> Result<Option<ScrollChange>, Refused> {
        let screen = read.byte(self.cursor)?;
        let after_screen = read.advance(self.cursor, 1)?;
        if screen & END_OF_CHANGES == 0 {
            let value = read.byte(after_screen)?;
            self.cursor = read.advance(after_screen, 1)?;
            Ok(Some(ScrollChange {
                screen,
                area: ScrollArea::from(value),
            }))
        } else {
            Ok(None)
        }
    }
}

fn scroll_changes(read: Reader<'_>, at: RomAddress) -> Result<Vec<ScrollChange>, Refused> {
    let walk = ChangeWalk { cursor: at };
    std::iter::repeat(())
        .scan(walk, |state, ()| state.next_change(read).transpose())
        .collect()
}

pub(crate) struct DecodedPopulation {
    pub(crate) plms: PlmPopulation,
    pub(crate) scroll_lists: ScrollLists,
}

struct PopulationWalk {
    cursor: RomAddress,
    scroll_changes: Vec<Vec<ScrollChange>>,
    scroll_lists: ScrollLists,
}

impl PopulationWalk {
    fn next_entry(&mut self, read: Reader<'_>) -> Result<Option<PlmEntry>, Refused> {
        let id = read.word(self.cursor)?;
        let after_id = read.advance(self.cursor, 2)?;
        if id == 0 {
            Ok(None)
        } else {
            self.entry(read, id, after_id).map(Some)
        }
    }

    fn entry(
        &mut self,
        read: Reader<'_>,
        id: u16,
        after_id: RomAddress,
    ) -> Result<PlmEntry, Refused> {
        let [x, y, argument_low, argument_high] = read.array(after_id)?;
        let next = read.advance(after_id, 4)?;
        let argument = u16::from_le_bytes([argument_low, argument_high]);
        let kind = match id {
            SCROLL => PlmKind::Scroll(self.scroll_list(read, argument)?),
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
        self.cursor = next;
        Ok(PlmEntry { kind, x, y })
    }

    fn scroll_list(&mut self, read: Reader<'_>, argument: u16) -> Result<ScrollChangesId, Refused> {
        let at = RomAddress::new(ROOM_BANK, argument);
        match self.scroll_lists.id(at) {
            Some(known) => Ok(known),
            None => self.new_scroll_list(read, at),
        }
    }

    fn new_scroll_list(
        &mut self,
        read: Reader<'_>,
        at: RomAddress,
    ) -> Result<ScrollChangesId, Refused> {
        let index = self
            .scroll_lists
            .next_index()
            .ok_or_else(|| read.refused(Why::Range))?;
        self.scroll_changes
            .push(scroll_changes(read.record("scroll changes"), at)?);
        self.scroll_lists.push(at);
        Ok(ScrollChangesId(index))
    }
}

pub(crate) fn population(rom: Lorom<'_>, at: RomAddress) -> Result<DecodedPopulation, Refused> {
    let read = Reader::new(rom, "PLM population");
    let mut walk = PopulationWalk {
        cursor: at,
        scroll_changes: Vec::new(),
        scroll_lists: ScrollLists::default(),
    };
    let entries = std::iter::repeat(())
        .scan(&mut walk, |state, ()| state.next_entry(read).transpose())
        .collect::<Result<Vec<PlmEntry>, Refused>>()?;
    Ok(DecodedPopulation {
        plms: PlmPopulation {
            entries,
            scroll_changes: walk.scroll_changes,
        },
        scroll_lists: walk.scroll_lists,
    })
}

#[cfg(test)]
mod tests;
