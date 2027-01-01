use crate::production::blackout::Fault;
use crate::state::video::{NmiBatch, StandingStrips};
use data::assets::samus::{
    TileStrip,
    body::{Standing, StandingStripId},
};
use render::sprite::{SpriteDrawRequest, SpriteFigure, SpritePiece};

use player::appearance::BodyObject;
use player::appearance::{BodyRow, ElevatorBody, ScreenPoint};
use render::budget;
use render::sprite::SpriteLayer;
use types::Pair;

pub(crate) struct StandingRequest {
    pub request: SpriteDrawRequest,
    pub strips: StandingStrips,
}

pub(crate) fn request(
    body: &ElevatorBody<&StandingStripId>,
    art: &Standing,
) -> Result<StandingRequest, Fault> {
    let figure = SpriteFigure::new(
        body.placements.iter().map(standing_piece).collect(),
        Vec::new(),
    )
    .ok_or(Fault::StandingPicture)?;
    let strips = standing_strips(body);
    if !strips.has_matching_upload(art) {
        return Err(Fault::StandingPicture);
    }
    let request = SpriteDrawRequest::unclipped(
        SpriteLayer::HeldSamus,
        figure,
        Pair { x: 0, y: 0 },
        budget::Placing::Wrapping,
    );
    Ok(StandingRequest { request, strips })
}

pub(crate) fn queue(
    batch: &mut NmiBatch,
    table: &mut render::sprite::SpriteTable,
    cursor: &mut render::budget::Cursor,
    StandingRequest { request, strips }: StandingRequest,
) -> Result<(), Fault> {
    let count = request.figure.count();
    if batch.is_overflowing(count) {
        return Err(Fault::StandingPicture);
    }
    let start = usize::from(batch.sprites.used().count());
    let end = start.saturating_add(usize::from(count.0));
    let group = batch
        .plan_sprite_layer(
            &data::assets::actors::BASE_COLOURS,
            SpriteLayer::HeldSamus,
            &[request],
        )
        .map_err(Fault::Sprites)?;
    super::sprites::table::stage(batch, (table, cursor), &group, start..end)
        .map_err(Fault::Sprites)?;
    batch.queue_standing_strips(strips);
    Ok(())
}

fn standing_strips(body: &ElevatorBody<&StandingStripId>) -> StandingStrips {
    StandingStrips {
        upper_first: body.strips[BodyRow::UpperFirst].copied(),
        upper_second: body.strips[BodyRow::UpperSecond].copied(),
        lower_first: body.strips[BodyRow::LowerFirst].copied(),
        lower_second: body.strips[BodyRow::LowerSecond].copied(),
    }
}

const fn standing_piece(piece: &BodyObject<ScreenPoint>) -> SpritePiece {
    let ScreenPoint(at) = piece.position;
    SpritePiece {
        offset: render::piece::PieceOffset::from_plane(low_pixels(at.x), low_pixels(at.y)),
        look: piece.style,
    }
}

const fn low_pixels(pixels: i64) -> i16 {
    let [a, b, ..] = pixels.to_le_bytes();
    i16::from_le_bytes([a, b])
}

pub(crate) struct StandingUploads<T> {
    pub upper_first: T,
    pub upper_second: Option<T>,
    pub lower_first: T,
    pub lower_second: Option<T>,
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
