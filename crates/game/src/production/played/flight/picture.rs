//! The flight's sprites drawn: the flight's report says which sprites are drawn, front first,
//! where each piece lands and each sprite's draw for the sprite budget; this writes each piece
//! with its drawing's picture and colour row where the budget places it.

use crate::exact::oam::PARKED as HIDDEN_PIECE;
use crate::intent::{Placing, SpriteDraw, SpritePiece};
use crate::production::sprite_budget::Refusal;
use crate::state::video::Video;
use data::assets::flight::{SpriteArt, SpritePictures};
use data::spritemap::Spritemap;
use screens_flight::{Appearance, DrawnSprite, FrameReport, Landing};
use types::Pair;
use types::sprite_budget::{Draw, Pieces};

/// Why the flight's sprites can't be drawn. Nothing is uploaded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// The sprite budget can't place a draw; the picture is then partway drawn.
    Sprites(Refusal),
    /// A sprite's pieces or its draw don't match its drawing's pieces.
    Unmatched,
}

/// Draw the sprites the flight reports this frame and publish them through NMI. An empty
/// picture clears the high table and hides the unused low entries by Y.
///
/// # Errors
/// [`Fault`] when a sprite doesn't match its drawing or the budget can't place it.
pub fn publish(
    video: &mut Video,
    report: &FrameReport,
    pictures: &SpritePictures,
) -> Result<(), Fault> {
    let with_pieces = report
        .sprites
        .iter()
        .filter(|sprite| !sprite.pieces.is_empty());
    if with_pieces.clone().count() != report.budget.len() {
        return Err(Fault::Unmatched);
    }
    let batch = &mut video.batch;
    batch.clear_high_oam();
    batch.restart_sprites();
    for (sprite, &draw) in with_pieces.zip(&report.budget) {
        let pieces = pieces(sprite, pictures)?;
        let counted = match draw {
            Draw::Capped(Pieces(count)) | Draw::Wrapping(Pieces(count)) => usize::from(count),
            Draw::Lone => 1,
        };
        if counted != pieces.pieces.len() {
            return Err(Fault::Unmatched);
        }
        batch
            .draw_sprites(draw.placing(), &pieces)
            .map_err(Fault::Sprites)?;
    }
    batch.finalise_oam();
    video.upload_oam();
    Ok(())
}

/// A drawn sprite's pieces, each its drawing's piece in order, where the flight lands it.
fn pieces(sprite: &DrawnSprite, pictures: &SpritePictures) -> Result<SpriteDraw, Fault> {
    let (map, art) = drawing(sprite.appearance, pictures);
    if map.entries.len() != sprite.pieces.len() {
        return Err(Fault::Unmatched);
    }
    let pieces = map
        .entries
        .iter()
        .zip(&sprite.pieces)
        .map(|(entry, landing)| {
            let mut look = entry.attributes;
            look.palette |= art.palette;
            SpritePiece {
                at: match *landing {
                    Landing::Shown(at) => Pair {
                        x: at.x.into(),
                        y: at.y.into(),
                    },
                    Landing::Hidden => HIDDEN_PIECE,
                },
                look,
                placing: Placing::Mapped(entry.size),
            }
        })
        .collect();
    Ok(SpriteDraw { pieces })
}

/// The drawing a sprite shows in its look, with its art's colour row.
const fn drawing(appearance: Appearance, pictures: &SpritePictures) -> (&Spritemap, &SpriteArt) {
    match appearance {
        Appearance::RushingStars => (&pictures.rushing.map, &pictures.rushing),
        Appearance::Drifting(kind) => {
            let art = pictures.drifting(kind);
            (&art.map, art)
        }
        Appearance::Vortex(look) => (pictures.vortex_look(look), &pictures.vortex),
    }
}
