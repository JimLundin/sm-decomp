use crate::reader::{Place, Reader, Refused, Why};
use actors::population::contact::{
    FigureContactReactions, FigureShotReaction, FigureTouchReaction,
};
use data::spritemap::{SpriteFigure, Spritemap};
use types::{ContactBoxOffsets, Pair};

const BOX_BYTES: usize = 12;
const PART_BYTES: usize = 8;

#[derive(Default)]
pub(crate) struct ContactFamily {
    pub(crate) reactions: Option<FigureContactReactions>,
}

impl ContactFamily {
    pub(crate) fn part(
        &mut self,
        read: Reader<'_>,
        map: Place,
        index: usize,
    ) -> Result<(Pair<i16>, SpriteFigure), Refused> {
        let at = read.advance(map, index.saturating_mul(PART_BYTES).saturating_add(2))?;
        let _ = read.advance(at, PART_BYTES - 1)?;
        let [x, y, pieces, boxes] = read.word_array(at)?;
        let offset = Pair {
            x: x.cast_signed(),
            y: y.cast_signed(),
        };
        let art = Place::new(at.bank, pieces);
        let sprites = read.spritemap(art)?;
        in_bank(
            read,
            art,
            sprites.entries.len(),
            crate::spritemap::ENTRY_BYTES,
        )?;
        let hitboxes = self.boxes(read, Place::new(at.bank, boxes))?;
        Ok((offset, actor_figure(read, &sprites, hitboxes)?))
    }

    fn boxes(&mut self, read: Reader<'_>, at: Place) -> Result<Vec<ContactBoxOffsets>, Refused> {
        let count = usize::from(read.word(at)?);
        in_bank(read, at, count, BOX_BYTES)?;
        (0..count)
            .map(|i| {
                let row = read.advance(at, i.saturating_mul(BOX_BYTES).saturating_add(2))?;
                let [left, top, right, bottom, touch, shot] = read.word_array(row)?;
                let reactions =
                    decode_reactions(touch, shot).ok_or_else(|| read.refused(Why::Unknown))?;
                self.agree(read, reactions)?;
                ContactBoxOffsets::try_from([left, top, right, bottom].map(u16::cast_signed))
                    .map_err(|_| read.refused(Why::Range))
            })
            .collect()
    }

    fn agree(
        &mut self,
        read: Reader<'_>,
        reactions: FigureContactReactions,
    ) -> Result<(), Refused> {
        if *self.reactions.get_or_insert(reactions) == reactions {
            Ok(())
        } else {
            Err(read.refused(Why::Layout))
        }
    }
}

fn in_bank(read: Reader<'_>, at: Place, count: usize, width: usize) -> Result<(), Refused> {
    let _ = read.advance(at, count.saturating_mul(width).saturating_add(1))?;
    Ok(())
}

pub(crate) fn actor_figure(
    read: Reader<'_>,
    map: &Spritemap,
    boxes: Vec<ContactBoxOffsets>,
) -> Result<SpriteFigure, Refused> {
    if map
        .entries
        .iter()
        .any(|entry| entry.attributes.palette != 0)
    {
        return Err(read.refused(Why::Layout));
    }
    let pieces = map
        .entries
        .iter()
        .map(|entry| entry.piece())
        .collect::<Option<_>>()
        .ok_or_else(|| read.refused(Why::Range))?;
    SpriteFigure::new(pieces, boxes).ok_or_else(|| read.refused(Why::Range))
}

const fn decode_reactions(touch: u16, shot: u16) -> Option<FigureContactReactions> {
    let touch_reaction = FigureTouchReaction(match touch {
        PLACED_TOUCH => PLACED_VENT,
        PUFF_TOUCH => PUFF,
        BODY_TOUCH => RIDLEY,
        _ => return None,
    });
    let shot_reaction = FigureShotReaction(match shot {
        PLACED_SHOT => PLACED_VENT,
        PUFF_SHOT => PUFF,
        BODY_SHOT => RIDLEY,
        _ => return None,
    });
    Some(FigureContactReactions {
        touch: touch_reaction,
        shot: shot_reaction,
    })
}

const PLACED_VENT: u16 = 1;
const PUFF: u16 = 2;
const RIDLEY: u16 = 3;
const PLACED_TOUCH: u16 = 0x8023;
const PLACED_SHOT: u16 = 0x802d;
const PUFF_TOUCH: u16 = 0xf03f;
const PUFF_SHOT: u16 = 0x804c;
const BODY_TOUCH: u16 = 0xdf59;
const BODY_SHOT: u16 = 0xdf8a;

#[cfg(test)]
mod tests;
