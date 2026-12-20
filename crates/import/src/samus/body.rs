use data::assets::samus::{Chest, ChestLayer, Frame, SpriteId, SpriteSheet};
use data::spritemap::{SpriteSize, SpritemapEntry};
use player::appearance::{
    ArtDisplacement, BodyPiece, ChestPiece, ObjectSize, ObjectStyle, StepPicture,
};
use types::Pair;

pub(super) fn step_picture(
    sheet: &SpriteSheet,
    chest: Chest,
    frame: &Frame,
) -> Option<StepPicture> {
    let map = |id: Option<SpriteId>| {
        let Some(id) = id else {
            return Some(None);
        };
        let map = sheet.sprite(id)?;
        Some(Some(map.entries.iter().map(body_piece).collect()))
    };
    Some(StepPicture {
        displacement: ArtDisplacement(i32::from(frame.origin_y)),
        upper: map(frame.top)?,
        chest: match frame.chest {
            ChestLayer::Shown => Some(chest_piece(chest)),
            ChestLayer::Hidden => None,
        },
        lower: map(frame.bottom)?,
    })
}

fn chest_piece(chest: Chest) -> ChestPiece {
    let look = chest.attributes;
    ChestPiece {
        left: i32::from(chest.left),
        up: i32::from(chest.up),
        tile: look.tile,
        palette: look.palette,
        priority: look.priority,
        flips: look.flip.axes(),
    }
}

pub(super) fn body_piece(entry: &SpritemapEntry) -> BodyPiece {
    let attributes = entry.attributes;
    BodyPiece {
        position: Pair {
            x: i32::from(entry.x),
            y: i32::from(entry.y.cast_signed()),
        },
        style: ObjectStyle {
            tile: attributes.tile,
            palette: attributes.palette,
            size: match entry.size {
                SpriteSize::Small => ObjectSize::Small,
                SpriteSize::Large => ObjectSize::Large,
            },
            priority: attributes.priority,
            flips: attributes.flip.axes(),
        },
    }
}
