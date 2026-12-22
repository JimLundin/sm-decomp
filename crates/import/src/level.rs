use crate::reader::{Reader, Refused, Why};
use crate::rom::{Lorom, RomAddress};
use data::level::{Block, Layer2Block, SCROLL_TABLE_BYTES, ScrollArea};
use data::room::Screens;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Level {
    pub layer1: Vec<Block>,
    pub layer2: Option<Vec<Layer2Block>>,
}

pub fn decode(bytes: &[u8]) -> Result<Level, Refused> {
    let layout = || Refused::new("level blocks", Why::Layout);
    let (size, rest) = bytes
        .split_first_chunk::<2>()
        .ok_or_else(|| Refused::new("level size", Why::Layout))?;
    let size = u16::from_le_bytes(*size);
    if size & 1 != 0 {
        return Err(Refused::new("level size", Why::Range));
    }
    let blocks = usize::from(size >> 1);
    let (layer1, rest) = rest
        .split_at_checked(usize::from(size))
        .ok_or_else(layout)?;
    let (bts, layer2) = rest.split_at_checked(blocks).ok_or_else(layout)?;
    let (layer1, []) = layer1.as_chunks::<2>() else {
        return Err(layout());
    };
    let (layer2, []) = layer2.as_chunks::<2>() else {
        return Err(layout());
    };
    let layer2 = match layer2.len() {
        0 => None,
        len if len == blocks => Some(
            layer2
                .iter()
                .copied()
                .map(u16::from_le_bytes)
                .map(Layer2Block::from_word)
                .collect(),
        ),
        _ => return Err(layout()),
    };
    let layer1 = layer1
        .iter()
        .zip(bts)
        .map(|(&word, &bts)| Block::new(u16::from_le_bytes(word), bts))
        .collect();
    Ok(Level { layer1, layer2 })
}

#[must_use]
const fn names_scroll_table(pointer: RomAddress) -> bool {
    pointer.offset & 0x8000 != 0
}

pub fn scroll_areas(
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
