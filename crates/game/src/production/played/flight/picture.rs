use crate::exact::oam::PARKED as HIDDEN_PIECE;
use crate::intent::{Placing, SpriteDraw, SpritePiece};
use crate::production::sprite_budget::Refusal;
use crate::state::video::Video;
use data::assets::flight::{SpriteArt, SpritePictures};
use data::spritemap::Spritemap;
use render::sprite_budget::{Draw, Pieces};
use scenes::flight::{Appearance, DrawnSprite, FlightReport, Landing};
use types::Pair;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Sprites(Refusal),
    Unmatched,
}

pub fn publish(
    video: &mut Video,
    report: &FlightReport,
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
    crate::exact::flight::write(&mut video.batch.registers, report);
    video.commit_registers();
    Ok(())
}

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
