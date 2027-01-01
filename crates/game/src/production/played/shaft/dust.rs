use data::assets::samus::JumpDustArt;
use player::appearance::{DustPlacement, MissingHalfHeight};
use render::sprite::SpriteLayer;
use types::{Pair, Px};

use super::super::{Content, Fault};
use render::sprite::SpriteDrawRequest;

pub(super) fn advance(
    samus: Option<&mut player::PlayerReport>,
    view: Pair<Px>,
    content: &Content,
) -> Result<DustPlacement, Fault> {
    let Some(player) = samus else {
        return Ok(DustPlacement::None);
    };
    let art = content.jump_dust_art.as_ref().ok_or(Fault::DustArt)?;
    let clip = art.clip();
    let drawing = player
        .touchdown_moves()
        .dust_drawing(view, clip, |figure| content.half_height(figure))
        .map_err(|MissingHalfHeight(figure)| Fault::Player(player::Unplayed::Body(figure.pose)))?;
    Ok(player.draw_kick_dust(drawing))
}

pub(crate) fn request(
    placement: DustPlacement,
    art: Option<&JumpDustArt>,
) -> Result<Option<SpriteDrawRequest>, Fault> {
    let DustPlacement::SmallSprite { left, top, look } = placement else {
        return Ok(None);
    };
    let attributes = art
        .map(|sheet| sheet.attributes(look))
        .ok_or(Fault::DustArt)?;
    let request = crate::exact::sprites::requests::lone(
        SpriteLayer::Effects,
        Pair {
            x: i16::from(left),
            y: i16::from(top),
        },
        attributes,
    )
    .ok_or(Fault::DustArt)?;
    Ok(Some(request))
}

#[cfg(test)]
mod tests;
