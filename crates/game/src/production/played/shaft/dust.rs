use data::assets::samus::WallJumpDustArt;
use player::appearance::MissingHalfHeight;
use render::budget::Placing;
use types::{Pair, Px};

pub(crate) use player::appearance::DustPlacement as Placement;

use super::super::{Content, Fault};
use crate::{intent::SpriteDraw, state::video::NmiBatch};

pub(super) fn advance(
    her: Option<&mut player::PlayerReport>,
    view: Pair<Px>,
    content: &Content,
) -> Result<Placement, Fault> {
    let Some(player) = her else {
        return Ok(Placement::None);
    };
    let art = content
        .wall_jump_dust_art
        .as_ref()
        .ok_or(Fault::WallJumpDustArt)?;
    let clip = art.clip();
    let drawing = player
        .touchdown_moves()
        .dust_drawing(view, clip, content)
        .map_err(|MissingHalfHeight(figure)| Fault::Player(player::Unplayed::Body(figure.pose)))?;
    Ok(player.draw_wall_jump_dust(drawing))
}

pub(crate) fn append(
    batch: &mut NmiBatch,
    placement: Placement,
    art: Option<&WallJumpDustArt>,
) -> Result<(), Fault> {
    match placement {
        Placement::None => (),
        Placement::HorizontalOnly { left } => {
            batch.write_clipped_puff_x(left).map_err(Fault::Sprites)?;
        }
        Placement::SmallSprite { left, top, look } => {
            let attributes = art
                .map(|sheet| sheet.attributes(look))
                .ok_or(Fault::WallJumpDustArt)?;
            let mut draw = SpriteDraw::default();
            draw.lone(
                Pair {
                    x: i32::from(left),
                    y: i32::from(top),
                },
                attributes,
            );
            batch
                .draw_sprites(Placing::Wrapping, &draw)
                .map_err(Fault::Sprites)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
