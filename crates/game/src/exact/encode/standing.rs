use crate::intent::{Placing, SpriteDraw, SpritePiece};
use crate::production::blackout::Fault;
use crate::samus_appearance_bridge::elevator::{self, Art};
use crate::state::video::{NmiBatch, StandingStrips};
use data::dma::RomWords;
use data::spritemap::{SpriteAttributes, SpriteSize};
use player::appearance::{BodyRow, ElevatorBody, ObjectSize};
use render::budget;
use types::Pair;

pub(crate) fn queue(
    batch: &mut NmiBatch,
    body: &ElevatorBody<&RomWords>,
    art: &Art,
) -> Result<(), Fault> {
    let start = usize::from(batch.sprites.0);
    let end = start.saturating_add(body.placements.len());
    let draw = SpriteDraw {
        pieces: body
            .placements
            .iter()
            .map(|piece| {
                let at = piece.position.0;
                let style = piece.style;
                let low = |pixels: i64| {
                    let [a, b, c, d, ..] = pixels.to_le_bytes();
                    i32::from_le_bytes([a, b, c, d])
                };
                SpritePiece {
                    at: Pair {
                        x: low(at.x),
                        y: low(at.y),
                    },
                    look: SpriteAttributes {
                        tile: style.tile,
                        palette: style.palette,
                        priority: style.priority,
                        flip: types::Flip::from_axes(style.flips),
                    },
                    placing: Placing::Mapped(match style.size {
                        ObjectSize::Small => SpriteSize::Small,
                        ObjectSize::Large => SpriteSize::Large,
                    }),
                }
            })
            .collect(),
    };
    let strips = StandingStrips {
        upper_first: body.strips[BodyRow::UpperFirst].copied(),
        upper_second: body.strips[BodyRow::UpperSecond].copied(),
        lower_first: body.strips[BodyRow::LowerFirst].copied(),
        lower_second: body.strips[BodyRow::LowerSecond].copied(),
    };
    if batch.reaches_the_table_end(&draw) || !elevator::accepts(art, strips) {
        return Err(Fault::StandingPicture);
    }
    super::sprites::clear_high_oam_slots(&mut batch.oam, start..end);
    batch
        .draw_sprites(budget::Placing::Wrapping, &draw)
        .map_err(Fault::Sprites)?;
    batch.standing_strips = strips;
    Ok(())
}
