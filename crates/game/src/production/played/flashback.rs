use data::assets::flashback::Scene;
use data::spritemap::Spritemap;
use render::Palette;
use render::sprite::{SpriteDrawRequest, SpriteFigure, SpriteLayer};
use scenes::flashback::{Art, BurstSize, FightDrawing};
pub use scenes::flashback::{
    Effects, EncounterState, EncounterTurn, FightCue, FlashRow, ReturnDissolve, RingKnockback,
    RoomBackgroundY, RoomPlay, Rules, ShotCandidate, ShotId, ShotKind,
};
use types::{Pair, Px};

use crate::production::sprite_budget::Refusal;

pub fn draw(
    state: &EncounterState,
    content: &Scene,
    camera: Pair<Px>,
) -> Result<Vec<SpriteDrawRequest>, Refusal> {
    let pictures = scenes::flashback::pictures(state, &content.scene);
    requests(&pictures, content, camera)
}

fn requests(
    pictures: &[FightDrawing],
    content: &Scene,
    camera: Pair<Px>,
) -> Result<Vec<SpriteDrawRequest>, Refusal> {
    let selected = pictures
        .iter()
        .filter_map(|picture| drawing(*picture, content, camera));
    let requests = selected.collect::<Result<Vec<_>, _>>()?;
    crate::exact::sprites::requests::mapped_run(requests)
}

fn drawing(
    picture: FightDrawing,
    content: &Scene,
    camera: Pair<Px>,
) -> Option<Result<SpriteDrawRequest, Refusal>> {
    let clip = art_clip(picture.art, content);
    let map = data::assets::flashback::picture(clip, picture.image)?;
    Some(place(map, picture, camera).ok_or(Refusal::Pieces))
}

const fn art_clip(art: Art, content: &Scene) -> &[Spritemap] {
    match art {
        Art::MotherBrain => content.art.brain.as_slice(),
        Art::Ring(_) => content.art.ring.as_slice(),
        Art::FlashbackBurst { size, .. } => match size {
            BurstSize::Small => content.art.small_burst.as_slice(),
            BurstSize::Large => content.art.large_burst.as_slice(),
        },
    }
}

fn place(map: &Spritemap, picture: FightDrawing, camera: Pair<Px>) -> Option<SpriteDrawRequest> {
    let Pair {
        x: core::num::Wrapping(camera_x),
        y: core::num::Wrapping(camera_y),
    } = camera;
    let Pair {
        x: core::num::Wrapping(x),
        y: core::num::Wrapping(y),
    } = picture.at;
    let scenes::flashback::ImagePalette(palette) = picture.palette;
    let pieces = map.entries.iter().map(|entry| recoloured(*entry, palette));
    let figure = SpriteFigure::new(pieces.collect::<Option<Vec<_>>>()?, Vec::new())?;
    let origin = Pair {
        x: x.wrapping_sub(camera_x).cast_signed(),
        y: y.wrapping_sub(camera_y).cast_signed(),
    };
    Some(SpriteDrawRequest::unclipped(
        SpriteLayer::SceneObjects,
        figure,
        origin,
        render::budget::Placing::Wrapping,
    ))
}

fn recoloured(
    entry: data::spritemap::SpritemapEntry,
    palette: u8,
) -> Option<render::sprite::SpritePiece> {
    let attributes = data::spritemap::SpriteAttributes {
        palette: entry.attributes.palette | palette,
        ..entry.attributes
    };
    data::spritemap::SpritemapEntry {
        attributes,
        ..entry
    }
    .wrapping_piece()
}

pub fn publish_flash(palette: &mut Palette, flash: FlashRow) {
    flash.apply_to(palette);
}

#[derive(Clone, Copy, Debug)]
pub enum Phase<'a> {
    Start(RoomBackgroundY),
    Turn(EncounterTurn<'a>),
    Held,
}

#[derive(Clone, Copy, Debug)]
pub struct Cut<'a> {
    pub phase: Phase<'a>,
    pub drawing: Option<Pair<Px>>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Publication {
    pub effects: Option<Effects>,
    pub draw: Option<Vec<SpriteDrawRequest>>,
    pub background_y: Option<RoomBackgroundY>,
}

pub(in crate::production) fn advance(
    state: &mut EncounterState,
    content: &Scene,
    rules: Rules,
    cut: Cut<'_>,
) -> Result<Publication, Refusal> {
    let effects = match cut.phase {
        Phase::Start(y) => {
            state.admit_start(y);
            None
        }
        Phase::Turn(current) => Some(scenes::flashback::beat(
            state,
            rules,
            current,
            &content.scene,
        )),
        Phase::Held => None,
    };
    Ok(Publication {
        effects,
        draw: cut
            .drawing
            .map(|camera| draw(state, content, camera))
            .transpose()?,
        background_y: cut.drawing.map(|_| state.background_y),
    })
}

#[cfg(test)]
mod tests;
