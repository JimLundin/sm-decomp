use crate::intent::{Placing, SpriteDraw, SpritePiece};
use crate::production::blackout::Fault;
use crate::state::video::{NmiBatch, StandingStrips};
use data::assets::samus::{
    TileStrip,
    body::{Standing, StandingStripId},
};
use data::spritemap::{SpriteAttributes, SpriteSize};
use player::appearance::{BodyRow, ElevatorBody, ObjectSize};
use render::budget;
use render::sprite::SpriteLayer;
use types::Pair;

pub(crate) fn queue(
    batch: &mut NmiBatch,
    body: &ElevatorBody<&StandingStripId>,
    art: &Standing,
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
                        flip: style.flip,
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
    if batch.reaches_the_table_end(&draw) || !strips.matches(art) {
        return Err(Fault::StandingPicture);
    }
    let group = batch
        .plan_sprite_draw(&draw, budget::Placing::Wrapping, SpriteLayer::HeldSamus)
        .map_err(Fault::Sprites)?;
    batch
        .write_sprite_group(&group, start..end)
        .map_err(Fault::Sprites)?;
    batch.standing_strips = strips;
    Ok(())
}

pub(crate) struct StandingUploads<T> {
    pub upper_first: T,
    pub upper_second: Option<T>,
    pub lower_first: T,
    pub lower_second: Option<T>,
}

impl StandingStrips {
    pub(crate) fn matches(self, art: &Standing) -> bool {
        self.uploads(art).is_some()
    }

    pub(crate) fn uploads(self, art: &Standing) -> Option<StandingUploads<&TileStrip>> {
        let upper_first = self.upper_first?;
        let lower_first = self.lower_first?;
        let upload = |id| art.uploads.get(&id).ok_or(());
        Some(StandingUploads {
            upper_first: upload(upper_first).ok()?,
            upper_second: self.upper_second.map(upload).transpose().ok()?,
            lower_first: upload(lower_first).ok()?,
            lower_second: self.lower_second.map(upload).transpose().ok()?,
        })
    }
}
