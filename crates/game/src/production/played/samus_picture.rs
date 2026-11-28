//! Connect the ordinary body admission and art to the room picture.

use boss_ceres_ridley::Stage;
use samus_appearance::{
    BodyDraw, OrdinaryBodyDraw, PassageDrawing, ProtectionTime, PushTime, RotatingView, ShaftView,
};
use samus_health::{PlayedFrame, ProtectionFrames};
use types::sprite_budget::Placing;
use types::{Pair, Parity, Position};

use crate::intent::SpriteDraw;
use crate::production::room_loading;
use crate::samus_appearance_bridge::body::{HerBody, sprite_draw};
use crate::state::video::NmiBatch;

use super::{Content, Fault, State, samus::Her};
use crate::production::connected::inputs::Inputs;

/// Her body's draws as the model hands them on, in order, each with its placing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct BodyDraws(pub(super) Vec<(Placing, SpriteDraw)>);

impl BodyDraws {
    fn of(draws: &[BodyDraw]) -> Self {
        Self(draws.iter().map(sprite_draw).collect())
    }

    /// Hand each draw to the sprite budget in order.
    pub(super) fn write(&self, batch: &mut NmiBatch) -> Result<(), Fault> {
        for (placing, draw) in &self.0 {
            batch.draw_sprites(*placing, draw).map_err(Fault::Sprites)?;
        }
        Ok(())
    }
}

/// What her drawing reads of the frame's inputs: the finished-frame parity, and whether a
/// special suit colour effect has time left, as observed.
pub(super) fn draw_facts(inputs: &Inputs) -> (Parity, bool) {
    (
        inputs.parity,
        inputs.activities[samus_appearance::Activity::SpecialColourTime],
    )
}

impl State {
    /// The rotating room's pivot and the view carried into the turn, or none outside it.
    fn rotating_view(&self) -> Option<RotatingView> {
        let view = self.passage.room.entry.view;
        view.affine().then(|| {
            let transform = view.transform();
            let [diagonal, cross, ..] = transform.matrix;
            let [x, y] = transform.centre;
            RotatingView {
                pivot: Pair {
                    x: core::num::Wrapping(x.cast_unsigned()),
                    y: core::num::Wrapping(y.cast_unsigned()),
                },
                view: ShaftView { diagonal, cross },
            }
        })
    }

    pub(super) fn ordinary_fight_body(
        &self,
        her: &Her,
        health: PlayedFrame,
        camera: Position,
        draw_at: Option<(Parity, bool)>,
        content: &Content,
    ) -> Result<Option<BodyDraws>, Fault> {
        let fight = self.station.stage == Stage::Calm && self.station.ridley.is_some();
        let shaft = self
            .station
            .escape_shaft
            .as_ref()
            .is_some_and(|shaft| !shaft.locked);
        if !fight && !shaft {
            return Ok(None);
        }
        let (Some(_), Some((parity, timed_special_colour))) =
            (content.samus_body_art.as_ref(), draw_at)
        else {
            return Ok(None);
        };
        let chance = OrdinaryBodyDraw {
            protected_while_drawn: health.protection_drawn != ProtectionFrames::ZERO,
            push_time_left: her.push_at_draw.any_left(),
            timed_special_colour,
            finished_frame_parity: parity,
        };
        if !chance.body_drawn() {
            return Ok(Some(BodyDraws::default()));
        }
        let draws = her
            .body_drawing(camera, self.rotating_view())
            .picture(&body_content(content))
            .map_err(|missing| Fault::SamusBody(missing.0.figure))?;
        Ok(Some(BodyDraws::of(&draws)))
    }

    pub(super) fn passage_shaft_body(
        &self,
        samus: samus_movement::Samus,
        camera: Position,
        (parity, timed_special_colour): (Parity, bool),
        content: &Content,
    ) -> Result<(Option<BodyDraws>, Option<BodyDraws>), Fault> {
        if content.samus_body_art.is_none() {
            return Ok((None, None));
        }
        let mut her = self.samus.held();
        her.samus = samus;
        let drawing = PassageDrawing {
            body: her.body_drawing(camera, self.rotating_view()),
            protection: ProtectionTime(u16::from(self.health.0.protection.get())),
            push: PushTime(samus.knockback.time_left.frames()),
            timed_special_colour,
            finished_frame_parity: parity,
        };
        let bodies = drawing
            .bodies(&body_content(content))
            .map_err(|missing| Fault::SamusBody(missing.0.figure))?;
        Ok((
            bodies.ordinary.as_deref().map(BodyDraws::of),
            Some(BodyDraws::of(&bodies.held)),
        ))
    }

    pub(super) fn write_ordinary_fight_body(
        &mut self,
        body: &BodyDraws,
    ) -> Result<core::ops::Range<usize>, Fault> {
        self.room_video.begin_ordinary_sprites();
        self.room_video.append_ordinary_body(body)
    }
}

/// Her body content from the imported art and her pose bodies.
pub(super) const fn body_content(content: &Content) -> HerBody<'_> {
    HerBody {
        art: content.samus_body_art.as_ref(),
        movement: &content.movement,
    }
}

impl Her {
    pub(super) fn publish_suit_colours(&self, palette: &mut world_doors::Palette) {
        if let (Some(row), Some(colours)) =
            (room_loading::suit_row(&mut palette.screen), self.colours)
        {
            *row = colours.0;
        }
    }
}
