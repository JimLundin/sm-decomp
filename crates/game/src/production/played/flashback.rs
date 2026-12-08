use crate::intent::{SpriteDraw, on_screen};
use data::assets::flashback::Scene;
use render::{Palette, ROW_COLOURS, RowColours};
use scenes::flashback::{Art, BurstSize};
pub use scenes::flashback::{
    Effects, EncounterState, FightCue, FlashRow, ReturnDissolve, RingKnockback, RoomBackgroundY,
    RoomPlay, Rules, ShotCandidate, ShotId, ShotKind,
};
use types::{Pair, Parity, Px};

pub const fn start(state: &mut EncounterState, background_y: RoomBackgroundY) {
    scenes::flashback::admit_start(state, background_y);
}

pub fn turn(
    state: &mut EncounterState,
    rules: Rules,
    parity: Parity,
    dissolve: ReturnDissolve,
    play: &RoomPlay,
    normal: RowColours,
) -> Effects {
    scenes::flashback::beat(state, rules, parity, dissolve, play, normal)
}

#[must_use]
pub fn draw(state: &EncounterState, art: &Scene, camera: Pair<Px>) -> SpriteDraw {
    let mut draw = SpriteDraw::default();
    for picture in scenes::flashback::pictures(state) {
        let clip = match picture.art {
            Art::MotherBrain => art.brain.as_slice(),
            Art::Ring(_) => art.ring.as_slice(),
            Art::FlashbackBurst { size, .. } => match size {
                BurstSize::Small => art.small_burst.as_slice(),
                BurstSize::Large => art.large_burst.as_slice(),
            },
        };
        if let Some(map) = clip.get(usize::from(picture.image.0).wrapping_sub(1)) {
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
    }
    draw
}

/// The palette's first sprite row, past the backgrounds' eight.
const SPRITE_ROWS_FROM: usize = 8;

pub fn publish_flash(palette: &mut Palette, flash: FlashRow) {
    let rows = palette.0.as_chunks_mut::<ROW_COLOURS>().0.iter_mut();
    if let Some(row) = rows.skip(SPRITE_ROWS_FROM).nth(usize::from(flash.sprite.0)) {
        *row = flash.row_colours().0;
    }
}

#[derive(Clone, Copy)]
pub enum Phase<'a> {
    Start(RoomBackgroundY),
    Turn {
        parity: Parity,
        dissolve: ReturnDissolve,
        play: &'a RoomPlay,
    },
    Held,
}

#[derive(Clone, Copy)]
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
    art: &Scene,
    rules: Rules,
    cut: Cut<'_>,
) -> Publication {
    let effects = match cut.phase {
        Phase::Start(y) => {
            start(state, y);
            None
        }
        Phase::Turn {
            parity,
            dissolve,
            play,
        } => Some(turn(state, rules, parity, dissolve, play, art.normal_boss)),
        Phase::Held => None,
    };
    Publication {
        effects,
        draw: cut.drawing.map(|camera| draw(state, art, camera)),
        background_y: cut.drawing.map(|_| state.background_y),
    }
}
