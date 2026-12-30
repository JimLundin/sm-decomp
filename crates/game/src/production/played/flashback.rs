use crate::intent::{PiecePlacement, PieceRows, SpriteDraw, on_screen};
use data::assets::flashback::Scene;
use data::spritemap::Spritemap;
use render::Palette;
use scenes::flashback::{Art, BurstSize, FightDrawing};
pub use scenes::flashback::{
    Effects, EncounterState, EncounterTurn, FightCue, FlashRow, ReturnDissolve, RingKnockback,
    RoomBackgroundY, RoomPlay, Rules, ShotCandidate, ShotId, ShotKind,
};
use types::{Pair, Px};

#[must_use]
pub fn draw(state: &EncounterState, content: &Scene, camera: Pair<Px>) -> SpriteDraw {
    let mut draw = SpriteDraw::default();
    for picture in scenes::flashback::pictures(state, &content.scene) {
        let clip = art_clip(picture.art, content);
        if let Some(map) = data::assets::flashback::picture(clip, picture.image) {
            place(&mut draw, map, picture, camera);
        }
    }
    draw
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

fn place(draw: &mut SpriteDraw, map: &Spritemap, picture: FightDrawing, camera: Pair<Px>) {
    let Pair {
        x: core::num::Wrapping(camera_x),
        y: core::num::Wrapping(camera_y),
    } = camera;
    let Pair {
        x: core::num::Wrapping(x),
        y: core::num::Wrapping(y),
    } = picture.at;
    let scenes::flashback::ImagePalette(palette) = picture.palette;
    draw.place_pieces(
        map,
        PiecePlacement {
            origin: Pair {
                x: on_screen(x, camera_x),
                y: on_screen(y, camera_y),
            },
            palette_bits: palette,
        },
        PieceRows::Mapped,
    );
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
    pub draw: Option<SpriteDraw>,
    pub background_y: Option<RoomBackgroundY>,
}

pub(in crate::production) fn advance(
    state: &mut EncounterState,
    content: &Scene,
    rules: Rules,
    cut: Cut<'_>,
) -> Publication {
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
    Publication {
        effects,
        draw: cut.drawing.map(|camera| draw(state, content, camera)),
        background_y: cut.drawing.map(|_| state.background_y),
    }
}

#[cfg(test)]
mod tests;
