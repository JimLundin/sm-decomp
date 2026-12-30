use crate::reader::{Reader, Refused, Why, complete_records};
use crate::rom::{Lorom, RomAddress};
use data::level::{Block, Layer2Block, SCROLL_TABLE_BYTES, ScrollArea};
use data::room::Screens;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Level {
    pub layer1: Vec<Block>,
    pub layer2: Option<Vec<Layer2Block>>,
}

fn foreground(words: &[[u8; 2]], bts: &[u8]) -> Option<Vec<Block>> {
    words
        .iter()
        .enumerate()
        .map(|(index, &word)| {
            bts.get(index)
                .map(|&value| Block::new(u16::from_le_bytes(word), value))
        })
        .collect()
}

pub(crate) fn decode(bytes: &[u8]) -> Result<Level, Refused> {
    let layout = || Refused::new("level blocks", Why::Layout);
    let (&size, rest) = bytes
        .split_first_chunk::<2>()
        .ok_or_else(|| Refused::new("level size", Why::Layout))?;
    let length = u16::from_le_bytes(size);
    if length & 1 != 0 {
        Err(Refused::new("level size", Why::Range))
    } else {
        let blocks = usize::from(length >> 1);
        let (layer1, remaining) = rest
            .split_at_checked(usize::from(length))
            .ok_or_else(layout)?;
        let (bts, layer2) = remaining.split_at_checked(blocks).ok_or_else(layout)?;
        let foreground_words = complete_records(layer1).ok_or_else(layout)?;
        let background_words = complete_records(layer2).ok_or_else(layout)?;
        let background = match background_words.len() {
            0 => Ok(None),
            len if len == blocks => Ok(Some(
                background_words
                    .iter()
                    .copied()
                    .map(u16::from_le_bytes)
                    .map(Layer2Block::from_word)
                    .collect(),
            )),
            _ => Err(layout()),
        }?;
        let words_layer = foreground(foreground_words, bts).ok_or_else(layout)?;
        Ok(Level {
            layer1: words_layer,
            layer2: background,
        })
    }
}

enum ScrollSource {
    Table(RomAddress),
    Inline(ScrollArea),
}

impl ScrollSource {
    #[must_use]
    fn decode(pointer: RomAddress) -> Self {
        if pointer.offset & 0x8000 != 0 {
            Self::Table(pointer)
        } else {
            let [low, _] = pointer.offset.to_le_bytes();
            Self::Inline(ScrollArea::from(low.wrapping_add(1)))
        }
    }
}

pub(crate) fn scroll_areas(
    rom: Lorom<'_>,
    pointer: RomAddress,
    size: Screens,
) -> Result<Vec<ScrollArea>, Refused> {
    let width = usize::from(size.width);
    let screens = size.count();
    match ScrollSource::decode(pointer) {
        ScrollSource::Table(address) => Ok(Reader::new(rom, "scroll areas")
            .bytes(address, SCROLL_TABLE_BYTES)?
            .iter()
            .copied()
            .map(ScrollArea::from)
            .collect()),
        ScrollSource::Inline(bottom) => {
            let top = screens.saturating_sub(width);
            Ok(core::iter::repeat_n(ScrollArea::Green, top)
                .chain(core::iter::repeat_n(bottom, screens.saturating_sub(top)))
                .collect())
        }
    }
}

#[cfg(test)]
mod tests;
