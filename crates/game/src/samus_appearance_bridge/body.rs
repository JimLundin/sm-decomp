use data::assets::samus::SamusAssets;
use data::assets::samus::body::BodyFrame;
use data::spritemap::{SpriteAttributes, SpriteSize};
use render::sprite_budget::Placing;
use samus_appearance::{
    BodyContent, BodyDraw, BodyLook, Figure, ObjectSize, ScreenPiece, Step, StepPicture,
};
use types::Pair;

use crate::intent::{self, SpriteDraw, SpritePiece};
use crate::production::{MovementContent, played::Fault};
use crate::state::video::SamusTileUploads;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BodyArt {
    assets: SamusAssets<BodyFrame<StepPicture>>,
}

impl BodyArt {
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

#[derive(Clone, Copy)]
pub struct HerBody<'a> {
    pub art: Option<&'a BodyArt>,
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
