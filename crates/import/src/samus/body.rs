use data::assets::samus::{Chest, ChestLayer, Frame, SpriteId, SpriteSheet};
use data::spritemap::{SpriteSize, SpritemapEntry};
use player::appearance::{ArtDisplacement, BodyPiece, ChestPiece, StepPicture};
use types::Pair;

pub(super) fn step_picture(
    sheet: &SpriteSheet,
    chest: Chest,
    frame: &Frame,
) -> Option<StepPicture> {
    let map = |id: Option<SpriteId>| {
        let Some(selected) = id else {
            return Some(None);
        };
        let map = sheet.sprite(selected)?;
        Some(Some(Option::from_iter(map.entries.iter().map(body_piece))?))
    };
    Some(StepPicture {
        displacement: ArtDisplacement(i32::from(frame.origin_y)),
        upper: map(frame.top)?,
        chest: match frame.chest {
            ChestLayer::Shown => Some(chest_piece(chest)?),
            ChestLayer::Hidden => None,
        },
        lower: map(frame.bottom)?,
    })
}

fn chest_piece(chest: Chest) -> Option<ChestPiece> {
    let look = chest.attributes.look(SpriteSize::Small)?;
    Some(ChestPiece {
        left: i32::from(chest.left),
        up: i32::from(chest.up),
        tile: look.picture,
        palette: look.colour_row,
        priority: look.priority,
        flip: look.flip,
    })
}

pub(super) fn body_piece(entry: &SpritemapEntry) -> Option<BodyPiece> {
    Some(BodyPiece {
        position: Pair {
            x: i32::from(entry.x),
            y: i32::from(entry.y.cast_signed()),
        },
        style: entry.attributes.look(entry.size)?,
    })
}
