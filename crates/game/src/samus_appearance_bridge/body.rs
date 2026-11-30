//! Look up the imported step pictures her ordinary body shows and map the model's
//! placed pieces into the engine's sprite draws.

use data::assets::samus::SamusAssets;
use data::assets::samus::body::BodyFrame;
use data::spritemap::{SpriteAttributes, SpriteSize};
use samus_appearance::{
    BodyContent, BodyDraw, BodyLook, Figure, ObjectSize, ScreenPiece, Step, StepPicture,
};
use types::Pair;
use types::sprite_budget::Placing;

use crate::intent::{self, SpriteDraw, SpritePiece};
use crate::production::{MovementContent, played::Fault};
use crate::state::video::SamusTileUploads;

/// Every clip's step pictures, by the clip's place in the imported assets and the step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BodyArt {
    assets: SamusAssets<BodyFrame<StepPicture>>,
}

impl BodyArt {
    /// Combine the imported sheet and its step pictures.
    #[must_use]
    pub const fn new(assets: SamusAssets<BodyFrame<StepPicture>>) -> Self {
        Self { assets }
    }

    pub(crate) fn publish_tiles(&self, video: &mut crate::state::video::Video) {
        video.transfer_samus_tiles(&self.assets.sheet, &self.assets.upload_sources);
    }

    pub(crate) fn uploads(&self, figure: Figure, step: Step) -> Result<SamusTileUploads, Fault> {
        let tiles = self
            .assets
            .clip(figure.pose, figure.sprite.into())
            .and_then(|clip| clip.frames.get(usize::from(step.0)))
            .and_then(|frame| frame.tiles)
            .ok_or(Fault::SamusTiles(figure))?;
        Ok(SamusTileUploads {
            top: Some(tiles.top),
            bottom: tiles.bottom,
        })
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
        art.assets
            .clip(look.figure.pose, look.figure.sprite.into())?
            .frames
            .get(usize::from(look.step.0))?
            .picture
            .as_ref()
    }

    fn half_height(&self, figure: &Figure) -> Option<u16> {
        self.movement.radius(figure.pose).map(|radius| radius.y.0)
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
