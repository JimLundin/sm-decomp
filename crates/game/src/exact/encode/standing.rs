use crate::intent::{Placing, SpriteDraw, SpritePiece};
use crate::production::blackout::Fault;
use crate::state::video::{NmiBatch, StandingStrips};
use data::assets::samus::{
    TileStrip,
    body::{Standing, StandingStripId},
};
use data::spritemap::{SpriteAttributes, SpriteSize};
use player::appearance::BodyObject;
use player::appearance::{BodyRow, ElevatorBody, ScreenPoint};
use render::budget;
use render::sprite::SpriteLayer;
use types::Pair;

pub(crate) fn queue(
    batch: &mut NmiBatch,
    body: &ElevatorBody<&StandingStripId>,
    art: &Standing,
) -> Result<(), Fault> {
    let budget::SlotsUsed(used) = batch.sprites.used;
    let start = usize::from(used);
    let end = start.saturating_add(body.placements.len());
    let draw = SpriteDraw {
        pieces: body.placements.iter().map(standing_piece).collect(),
    };
    let strips = StandingStrips {
        upper_first: body.strips[BodyRow::UpperFirst].copied(),
        upper_second: body.strips[BodyRow::UpperSecond].copied(),
        lower_first: body.strips[BodyRow::LowerFirst].copied(),
        lower_second: body.strips[BodyRow::LowerSecond].copied(),
    };
    if batch.is_overflowing(&draw) || !strips.has_matching_upload(art) {
        Err(Fault::StandingPicture)
    } else {
        let group = batch
            .plan_sprite_draw(&draw, budget::Placing::Wrapping, SpriteLayer::HeldSamus)
            .map_err(Fault::Sprites)?;
        batch
            .write_sprite_group(&group, start..end)
            .map_err(Fault::Sprites)?;
        batch.stage_standing_strips(strips);
        Ok(())
    }
}

const fn standing_piece(piece: &BodyObject<ScreenPoint>) -> SpritePiece {
    let ScreenPoint(at) = piece.position;
    let style = piece.style;
    SpritePiece {
        at: Pair {
            x: low_pixels(at.x),
            y: low_pixels(at.y),
        },
        look: SpriteAttributes {
            tile: style.picture.get(),
            palette: style.colour_row.get(),
            priority: style.priority.get(),
            flip: style.flip,
        },
        placing: Placing::Mapped(match style.size {
            render::sprite::SpriteSize::Small => SpriteSize::Small,
            render::sprite::SpriteSize::Large => SpriteSize::Large,
        }),
    }
}

const fn low_pixels(pixels: i64) -> i32 {
    let [a, b, c, d, ..] = pixels.to_le_bytes();
    i32::from_le_bytes([a, b, c, d])
}

pub(crate) struct StandingUploads<T> {
    pub upper_first: T,
    pub upper_second: Option<T>,
    pub lower_first: T,
    pub lower_second: Option<T>,
}

impl NmiBatch {
    const fn stage_standing_strips(&mut self, strips: StandingStrips) {
        self.standing_strips = strips;
    }
}

impl StandingStrips {
    pub(crate) fn has_matching_upload(self, art: &Standing) -> bool {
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
