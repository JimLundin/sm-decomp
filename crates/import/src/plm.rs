//! Room PLM populations, decoded into typed entries.
//!
//! A population entry is six bytes, the PLM ID, the block's
//! X and Y and the room argument; a zero ID ends the list. A header is the setup routine's
//! pointer and the instruction list's.
//!
//! The scroll PLM's room argument points at its scroll changes: byte pairs,
//! a screen and its new scroll area, ended by a byte with bit 7 set.

use crate::rom::{AddressError, Lorom, RomAddress};
use data::level::ScrollArea;
use data::plm::{
    DOWN_EXTENSION, Extension, ItemPlm, LEFT_EXTENSION, MORPH_BALL, PlmEntry, PlmKind,
    PlmPopulation, RIGHT_EXTENSION, SCROLL, ScrollChange, ScrollChangesId, UP_EXTENSION,
};

/// Populations and scroll changes.
const ROOM_BANK: u8 = 0x8f;
/// A scroll change list ends at a byte with this bit set (`$84:8B6B`).
const END_OF_CHANGES: u8 = 0x80;

/// Where each scroll change list of a population is, by its [`ScrollChangesId`]: the ROM
/// addresses its scroll PLMs' room arguments name, which only the decoder and verification
/// read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScrollLists(pub Vec<RomAddress>);

impl ScrollLists {
    /// The list at `at`, a scroll PLM's room argument, if the population names it.
    #[must_use]
    pub fn id(&self, at: RomAddress) -> Option<ScrollChangesId> {
        self.0
            .iter()
            .position(|&known| known == at)
            .and_then(|index| u16::try_from(index).ok())
            .map(ScrollChangesId)
    }
}

/// Why a population doesn't decode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlmError {
    /// A read outside the image.
    Address(AddressError),
    /// The list runs past its bank's end.
    BankEnd(RomAddress),
    /// More scroll change lists than a [`ScrollChangesId`] counts.
    TooManyLists,
}

impl From<AddressError> for PlmError {
    fn from(error: AddressError) -> Self {
        Self::Address(error)
    }
}

/// `N` bytes at `at`, and the address after them.
fn take<const N: usize>(rom: Lorom<'_>, at: RomAddress) -> Result<([u8; N], RomAddress), PlmError> {
    let bytes = rom.read(at, N)?;
    let array = <[u8; N]>::try_from(bytes).map_err(|_| PlmError::BankEnd(at))?;
    let next = at.advance(N).ok_or(PlmError::BankEnd(at))?;
    Ok((array, next))
}

/// The scroll change list at `at`: each screen and the area it takes, to its end. The original
/// writes whatever byte a change holds, so one that is no area stays [`ScrollArea::Unknown`].
///
/// # Errors
///
/// [`PlmError`] if the list is outside the image.
// The list's reader is `$84:8B68`.
pub fn scroll_changes(rom: Lorom<'_>, at: RomAddress) -> Result<Vec<ScrollChange>, PlmError> {
    let mut changes = Vec::new();
    let mut cursor = at;
    loop {
        let ([screen], after_screen) = take::<1>(rom, cursor)?;
        if screen & END_OF_CHANGES != 0 {
            return Ok(changes);
        }
        let ([value], next) = take::<1>(rom, after_screen)?;
        changes.push(ScrollChange {
            screen,
            area: ScrollArea::from(value),
        });
        cursor = next;
    }
}

/// Decode the population at `at`, with where its scroll change lists are.
///
/// # Errors
///
/// [`PlmError`] if the population or one of its scroll change lists is outside the image.
pub fn population(
    rom: Lorom<'_>,
    at: RomAddress,
) -> Result<(PlmPopulation, ScrollLists), PlmError> {
    let mut decoded = PlmPopulation::default();
    let mut lists = ScrollLists::default();
    let mut cursor = at;
    loop {
        let ([id_low, id_high], after_id) = take::<2>(rom, cursor)?;
        let id = u16::from_le_bytes([id_low, id_high]);
        if id == 0 {
            return Ok((decoded, lists));
        }
        let ([x, y, argument_low, argument_high], next) = take::<4>(rom, after_id)?;
        let argument = u16::from_le_bytes([argument_low, argument_high]);
        let kind = match id {
            SCROLL => {
                let list = RomAddress::new(ROOM_BANK, argument);
                if let Some(known) = lists.id(list) {
                    PlmKind::Scroll(known)
                } else {
                    let index = u16::try_from(lists.0.len()).map_err(|_| PlmError::TooManyLists)?;
                    decoded.scroll_changes.push(scroll_changes(rom, list)?);
                    lists.0.push(list);
                    PlmKind::Scroll(ScrollChangesId(index))
                }
            }
            RIGHT_EXTENSION => PlmKind::Extension(Extension::Right),
            LEFT_EXTENSION => PlmKind::Extension(Extension::Left),
            DOWN_EXTENSION => PlmKind::Extension(Extension::Down),
            UP_EXTENSION => PlmKind::Extension(Extension::Up),
            MORPH_BALL => PlmKind::Item(ItemPlm::MorphBall, argument),
            id => PlmKind::Unmodelled { id, argument },
        };
        decoded.entries.push(PlmEntry { kind, x, y });
        cursor = next;
    }
}

#[cfg(test)]
mod tests;

// ROM sources for the data above, kept out of the public docs (the original's bank and
// RAM addresses, as the decoders use them):
// Room PLM populations, decoded from bank `$8F` into typed entries.
// Bank $84 log (<https://patrickjohnston.org/bank/84>), spawn room PLM (`$84:846A`): a
// population entry is six bytes, the PLM ID (its header's offset in bank `$84`), the block's
// The scroll PLM's room argument points into bank `$8F` at its scroll changes: byte pairs,
// a screen and its new scroll area, ended by a byte with bit 7 set (`$84:8B55`).
// `$B63B`: horizontal, BTS `$FF`, the block to the left.
// `$B63F`: horizontal, BTS 1.
// `$B643`: vertical, BTS `$FF`, the block above.
// `$B647`: vertical, BTS 1, the block below.
// `$EF23`.
// One scroll change: screen `screen`'s scroll area becomes `area` (`$84:8B71`).
// The PLM ID the original keeps in the slot (`$84:84AD`).
