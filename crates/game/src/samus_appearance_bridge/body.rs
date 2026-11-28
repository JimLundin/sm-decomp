//! Convert her imported clips into the step pictures her ordinary body shows, and the model's
//! placed pieces into the engine's sprite draws.

use data::assets::samus::{Chest, Frame, SamusAssets, SpriteId, SpriteSheet};
use data::spritemap::{SpriteAttributes, SpriteSize, SpritemapEntry};
use samus_appearance::{
    ArtDisplacement, BodyContent, BodyDraw, BodyLook, BodyPiece, ChestPiece, Figure, ObjectSize,
    ObjectStyle, ScreenPiece, StepPicture,
};
use types::Pair;
use types::sprite_budget::Placing;

use crate::intent::{self, SpriteDraw, SpritePiece};
use crate::production::MovementContent;

/// Every clip's step pictures, by the clip's place in the imported assets and the step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BodyArt {
    assets: SamusAssets,
    /// Per clip, per frame: its picture, or none where a map it names is missing.
    pictures: Vec<Vec<Option<StepPicture>>>,
}

impl BodyArt {
    /// The step pictures of `assets`' clips.
    #[must_use]
    pub fn new(assets: SamusAssets) -> Self {
        let pictures = assets
            .clips
            .iter()
            .map(|clip| {
                clip.frames
                    .iter()
                    .map(|frame| step_picture(&assets.sheet, assets.chest, frame))
                    .collect()
            })
            .collect();
        Self { assets, pictures }
    }
}

/// Her body content: the step pictures, and the bodies' vertical half-sizes from movement's
/// content.
#[derive(Clone, Copy)]
pub struct HerBody<'a> {
    /// The step pictures; none has no picture for any look.
    pub art: Option<&'a BodyArt>,
    /// Her pose bodies.
    pub movement: &'a MovementContent,
}

impl BodyContent for HerBody<'_> {
    fn step_picture(&self, look: &BodyLook) -> Option<&StepPicture> {
        let art = self.art?;
        let clip = art
            .assets
            .clip_index(look.figure.pose, look.figure.sprite.into())?;
        art.pictures
            .get(clip)?
            .get(usize::from(look.step.0))?
            .as_ref()
    }

    fn half_height(&self, figure: &Figure) -> Option<u16> {
        self.movement.radius(figure.pose).map(|radius| radius.y.0)
    }
}

fn step_picture(sheet: &SpriteSheet, chest: Chest, frame: &Frame) -> Option<StepPicture> {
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
pub(crate) fn body_piece(entry: &SpritemapEntry) -> BodyPiece {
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

/// One of the model's body draws as the engine's sprite draw, with its placing.
#[must_use]
pub fn sprite_draw(draw: &BodyDraw) -> (Placing, SpriteDraw) {
    let piece = |piece: &ScreenPiece| {
        let style = piece.style;
        SpritePiece {
            at: Pair {
                x: i32::from(piece.position.x),
                y: i32::from(piece.position.y),
            },
            look: SpriteAttributes {
                tile: style.tile,
                palette: style.palette,
                priority: style.priority,
                flip_x: style.flips.x,
                flip_y: style.flips.y,
            },
            placing: match (draw.placing, style.size) {
                (Placing::Lone, _) => intent::Placing::Lone,
                (_, ObjectSize::Small) => intent::Placing::Mapped(SpriteSize::Small),
                (_, ObjectSize::Large) => intent::Placing::Mapped(SpriteSize::Large),
            },
        }
    };
    (
        draw.placing,
        SpriteDraw {
            pieces: draw.pieces.iter().map(piece).collect(),
        },
    )
}
