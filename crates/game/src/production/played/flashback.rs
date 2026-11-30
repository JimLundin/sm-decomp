use crate::intent::{SpriteDraw, on_screen};
use data::assets::flashback::Scene;
use screens_flashback::Art;
pub use screens_flashback::{
    Effects, HurtColours, IntroRequest, ReturnDissolve, RingKnockback, RoomPlay, Rules,
    ShotCandidate, ShotId, ShotKind,
};
use types::flashback::BurstPlace;
pub use types::flashback::{EncounterState, RoomBackgroundY};
use types::{Colour, Pair, Palette, Parity, Px, ROW_COLOURS, RowColours};

pub const fn start(state: &mut EncounterState, background_y: RoomBackgroundY) {
    screens_flashback::admit_start(state, background_y);
}

pub fn turn(
    state: &mut EncounterState,
    rules: Rules,
    parity: Parity,
    dissolve: ReturnDissolve,
    play: &RoomPlay,
) -> Effects {
    screens_flashback::beat(state, rules, parity, dissolve, play)
}

#[must_use]
pub fn draw(state: &EncounterState, art: &Scene, camera: Pair<Px>) -> SpriteDraw {
    let mut draw = SpriteDraw::default();
    for picture in screens_flashback::pictures(state) {
        let clip = match picture.art {
            Art::MotherBrain => art.brain.as_slice(),
            Art::Ring(_) => art.ring.as_slice(),
            Art::Burst(BurstPlace::Near | BurstPlace::Low | BurstPlace::High) => {
                art.small_burst.as_slice()
            }
            Art::Burst(
                BurstPlace::Centre
                | BurstPlace::UpperRight
                | BurstPlace::LowerLeft
                | BurstPlace::UpperLeft
                | BurstPlace::LowerRight,
            ) => art.large_burst.as_slice(),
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

#[must_use]
pub const fn flash_colours(art: &Scene, flash: HurtColours) -> RowColours {
    match flash {
        HurtColours::White => RowColours([Colour::from_channels([31; 3]); ROW_COLOURS]),
        HurtColours::Normal => art.normal_boss,
    }
}

pub const fn publish_flash(palette: &mut Palette, row: RowColours) {
    if let Some(boss) = palette.0.as_chunks_mut::<ROW_COLOURS>().0.last_mut() {
        *boss = row.0;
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
    pub colours: Option<RowColours>,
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
        } => Some(turn(state, rules, parity, dissolve, play)),
        Phase::Held => None,
    };
    Publication {
        effects,
        colours: effects
            .and_then(|effects| effects.palette)
            .map(|flash| flash_colours(art, flash)),
        draw: cut.drawing.map(|camera| draw(state, art, camera)),
        background_y: cut.drawing.map(|_| state.background_y),
    }
}
