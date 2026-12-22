use crate::reader::{Reader, Refused, Why};
use crate::rom::{Lorom, RomAddress};
use data::level::{Block, Layer2Block, SCROLL_TABLE_BYTES, ScrollArea};
use data::room::Screens;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Level {
    pub layer1: Vec<Block>,
    pub layer2: Option<Vec<Layer2Block>>,
}

pub(crate) fn decode(bytes: &[u8]) -> Result<Level, Refused> {
    let layout = || Refused::new("level blocks", Why::Layout);
    let (size, rest) = bytes
        .split_first_chunk::<2>()
        .ok_or_else(|| Refused::new("level size", Why::Layout))?;
    let length = u16::from_le_bytes(*size);
    if length & 1 != 0 {
        return Err(Refused::new("level size", Why::Range));
    }
    let blocks = usize::from(length >> 1);
    let (layer1, remaining) = rest
        .split_at_checked(usize::from(length))
        .ok_or_else(layout)?;
    let (bts, layer2) = remaining.split_at_checked(blocks).ok_or_else(layout)?;
    let words = |data: &[u8]| -> Vec<u16> {
        data.as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect()
    };
    let background = match layer2.len() {
        0 => None,
        len if len == usize::from(length) => Some(
            words(layer2)
                .into_iter()
                .map(Layer2Block::from_word)
                .collect(),
        ),
        _ => return Err(layout()),
    };
    let words_layer = words(layer1)
        .into_iter()
        .zip(bts)
        .map(|(word, &value)| Block::new(word, value))
        .collect();
    Ok(Level {
        layer1: words_layer,
        layer2: background,
    })
}

#[must_use]
const fn names_scroll_table(pointer: RomAddress) -> bool {
    pointer.offset & 0x8000 != 0
}

pub(crate) fn scroll_areas(
    rom: Lorom<'_>,
    pointer: RomAddress,
    size: Screens,
) -> Result<Vec<ScrollArea>, Refused> {
    let width = usize::from(size.width);
    let screens = width.wrapping_mul(usize::from(size.height));
    if !names_scroll_table(pointer) {
        let [low, _] = pointer.offset.to_le_bytes();
        let bottom = ScrollArea::from(low.wrapping_add(1));
        let top = screens.saturating_sub(width);
        let mut areas = vec![ScrollArea::Green; top];
        areas.resize(screens, bottom);
        return Ok(areas);
    }
    Ok(Reader::new(rom, "scroll areas")
        .bytes(pointer, SCROLL_TABLE_BYTES)?
        .iter()
        .copied()
        .map(ScrollArea::from)
        .collect())
}

#[cfg(test)]
mod tests;
