//! Convert the loaded sprite maps to the appearance model's picture records.

use data::assets::samus::body::BodyFrame;
use data::assets::samus::{Chest, Frame, PoseArt, SamusAssets, SpriteId, SpriteSheet, map};
use data::spritemap::{SpriteSize, SpritemapEntry};
use samus_appearance::{
    ArtDisplacement, BodyPiece, ChestPiece, ObjectSize, ObjectStyle, StepPicture,
};
use types::Pair;

use super::{Tables, pose_fault};
use crate::reader::{Refused, Why};

pub(super) fn project(
    assets: SamusAssets,
    tables: &Tables,
) -> Result<SamusAssets<BodyFrame<StepPicture>>, Refused> {
    let SamusAssets {
        sheet,
        clips,
        unkeyed,
        upload_sources,
        chest,
    } = assets;
    let clips = map::MAP
        .iter()
        .zip(clips)
        .map(|(entry, clip)| {
            let missing = || pose_fault(entry.id, "picture step", Why::Layout);
            let list = tables.delays.of(entry.id).ok_or_else(missing)?;
            let frames = list
                .steps()
                .map(|(frame, _)| {
                    let frame = clip.frames.get(usize::from(frame.0)).ok_or_else(missing)?;
                    Ok(BodyFrame {
                        picture: step_picture(&sheet, chest, frame),
                        tiles: frame.tiles,
                    })
                })
                .collect::<Result<_, Refused>>()?;
            Ok(PoseArt {
                key: clip.key,
                worn: clip.worn,
                frames,
            })
        })
        .collect::<Result<_, Refused>>()?;
    Ok(SamusAssets {
        sheet,
        clips,
        unkeyed,
        upload_sources,
        chest,
    })
}

pub(super) fn step_picture(
    sheet: &SpriteSheet,
    chest: Chest,
    frame: &Frame,
) -> Option<StepPicture> {
    // A frame that names a map the sheet lacks has no picture.
    let map = |id: Option<SpriteId>| {
        id.map_or(Some(None), |id| {
            sheet
                .sprite(id)
                .map(|map| Some(map.entries.iter().map(body_piece).collect()))
        })
    };
    Some(StepPicture {
        displacement: ArtDisplacement(i32::from(frame.origin_y)),
        upper: map(frame.top)?,
        chest: frame.chest.then(|| chest_piece(chest)),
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
        flips: Pair {
            x: look.flip_x,
            y: look.flip_y,
        },
    }
}

/// An imported map entry as a body piece offset from the art origin.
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
            flips: Pair {
                x: attributes.flip_x,
                y: attributes.flip_y,
            },
        },
    }
}
