use crate::intent::{SpriteDraw, on_screen};
use data::assets::flashback::Scene;
use render::Palette;
use scenes::flashback::{Art, BurstSize};
pub use scenes::flashback::{
    Effects, EncounterState, EncounterTurn, FightCue, FlashRow, ReturnDissolve, RingKnockback,
    RoomBackgroundY, RoomPlay, Rules, ShotCandidate, ShotId, ShotKind,
};
use types::{Pair, Px};

#[must_use]
pub fn draw(state: &EncounterState, content: &Scene, camera: Pair<Px>) -> SpriteDraw {
    let mut draw = SpriteDraw::default();
    for picture in scenes::flashback::pictures(state, &content.scene) {
        let clip = match picture.art {
            Art::MotherBrain => content.art.brain.as_slice(),
            Art::Ring(_) => content.art.ring.as_slice(),
            Art::FlashbackBurst { size, .. } => match size {
                BurstSize::Small => content.art.small_burst.as_slice(),
                BurstSize::Large => content.art.large_burst.as_slice(),
            },
        };
        let Some(map) = data::assets::flashback::picture(clip, picture.image) else {
            continue;
        };
        let next = draw.pieces.len();
        draw.place(
            map,
            Pair {
                x: on_screen(picture.at.x.0, camera.x.0),
                y: on_screen(picture.at.y.0, camera.y.0),
            },
        );
        for piece in draw.pieces.iter_mut().skip(next) {
            piece.look.palette |= picture.palette.0;
        }
    }
    draw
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
            scenes::flashback::admit_start(state, y);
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
