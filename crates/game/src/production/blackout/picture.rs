use super::Fault;
use crate::exact::sprites::attributes;
use crate::production::hud::countdown_art;
use crate::production::sprite_budget::Refusal;
use crate::state::video::{NmiBatch, Video, VramWord};
use data::assets::actors::BASE_COLOURS;
use data::assets::countdown::Figures;
use data::assets::shaft::PlatformTile;
use hud::{CountdownContribution, CountdownPicture};
use render::SpriteSet;
use render::budget::{Rules, SlotsUsed};
use render::sprite::{SpriteFrameInputs, SpritePiece};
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
        .sprite_contribution(
            || Ok::<_, Fault>(&art),
            SpriteFrameInputs {
                rules: Rules::REFERENCE,
                sets: &BASE_COLOURS,
            },
            SlotsUsed::NONE,
        )
        .map_err(|why| {
            why.missing_owner()
                .map(Refusal::NoOwnerSet)
                .map(Fault::Sprites)
                .unwrap_or(Fault::Timer)
        })?;
    let CountdownContribution::Placed(placed) = planned else {
        return Err(Fault::Timer);
    };
    let layout = picture.layout(&art.pieces()).ok_or(Fault::Timer)?;
    let colours = BASE_COLOURS
        .sprite(layout.colours)
        .map_err(|owner| Fault::Sprites(Refusal::NoOwnerSet(owner)))?;
    batch
        .write_sprite_group(&placed, 0..placed.writes.len())
        .map_err(Fault::Sprites)?;
    Ok(layout
        .figures
        .iter()
        .flat_map(|part| art.of(part.figure).pieces())
        .map(|piece| timer_sprite(piece, colours))
        .collect())
}

fn timer_sprite(piece: &SpritePiece, colours: SpriteSet) -> TimerSprite {
    let look = data::spritemap::SpriteAttributes {
        palette: colours.get(),
        ..attributes(piece.look)
    };
    TimerSprite(look.word())
}
