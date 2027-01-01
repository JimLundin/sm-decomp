use super::Fault;
use crate::exact::sprites::attributes;
use crate::production::hud::countdown_art;
use crate::production::sprite_budget::Refusal;
use crate::state::video::{NmiBatch, Video, VramWord};
use data::assets::actors::BASE_COLOURS;
use data::assets::countdown::Figures;
use data::assets::shaft::PlatformTile;
use hud::{CountdownContribution, CountdownPicture};
use render::budget::SlotsUsed;
use render::sprite::SpriteFrameInputs;
use render::sprite::SpriteTable;
use scenes::blackout::TimerSprite;
use serde::{Deserialize, Serialize};
pub type Tables = crate::exact::encode::staged::Staged<SpriteTable, SpriteTable>;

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
    table: &mut render::sprite::SpriteTable,
    cursor: &mut render::budget::Cursor,
    figures: &Figures,
    picture: CountdownPicture,
) -> Result<Vec<TimerSprite>, Fault> {
    let art = countdown_art(figures).map_err(|_| Fault::Picture)?;
    let planned = picture
        .sprite_contribution(
            || Ok::<_, Fault>(&art),
            SpriteFrameInputs {
                rules: cursor.rules,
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
    crate::exact::sprites::table::stage(batch, table, cursor, &placed, 0..placed.writes.len())
        .map_err(Fault::Sprites)?;
    Ok(placed
        .writes
        .iter()
        .map(|write| TimerSprite(attributes(write.look).word()))
        .collect())
}

pub(super) fn publish(
    tables: &mut Tables,
    cursor: &mut render::budget::Cursor,
) -> Result<(), Fault> {
    if cursor.used != SlotsUsed::NONE {
        tables
            .prepared
            .finish(cursor.used)
            .map_err(|_| Fault::Picture)?;
    }
    tables.install(None, super::PassagePublication::Publishes);
    *cursor = render::budget::Cursor::start(cursor.rules);
    Ok(())
}

#[cfg(test)]
mod tests;
