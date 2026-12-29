use super::Fault;
use crate::exact::sprites::attributes;
use crate::production::hud::countdown_art;
use crate::state::video::{NmiBatch, Video, VramWord};
use data::assets::countdown::Figures;
use data::assets::shaft::PlatformTile;
use hud::{CountdownContribution, CountdownPicture};
use render::budget::{Rules, SlotsUsed};
use scenes::blackout::TimerSprite;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Platform {
    pub start: VramWord,
    pub tiles: [PlatformTile; 4],
}

impl Platform {
    pub(in crate::production) fn publish(self, video: &mut Video) -> Result<(), Fault> {
        crate::exact::encode::room::platform(video, self.start, self.tiles)
            .map_err(|_| Fault::Picture)
    }
}

pub(super) fn draw(
    batch: &mut NmiBatch,
    figures: &Figures,
    picture: CountdownPicture,
) -> Result<Vec<TimerSprite>, Fault> {
    let art = countdown_art(figures).map_err(|_| Fault::Picture)?;
    let planned = picture
        .sprite_contribution(|| Ok::<_, Fault>(&art), Rules::REFERENCE, SlotsUsed::NONE)
        .map_err(|_| Fault::Timer)?;
    let CountdownContribution::Placed(placed) = planned else {
        return Err(Fault::Timer);
    };
    let layout = picture.layout(&art.pieces()).ok_or(Fault::Timer)?;
    batch
        .write_sprite_group(&placed, 0..placed.writes.len())
        .map_err(Fault::Sprites)?;
    Ok(layout
        .figures
        .iter()
        .flat_map(|part| art.of(part.figure).pieces())
        .map(|piece| timer_sprite(piece, layout.colours))
        .collect())
}

fn timer_sprite(piece: &render::sprite::SpritePiece, colours: hud::SpriteColourSet) -> TimerSprite {
    let look = data::spritemap::SpriteAttributes {
        palette: colours.number(),
        ..attributes(piece.look)
    };
    TimerSprite(look.word())
}
