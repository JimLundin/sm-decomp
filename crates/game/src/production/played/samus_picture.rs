use crate::production::played::room_video::RoomVideo;
use actors::ceres::Stage;
use actors::ceres::picture::{BodyChoice, ShaftPictureOpportunity, ShaftPictureOrder};
use player::appearance::{
    BodyDraw, OrdinaryBodyDraw, PassageDrawing, RotatingView, ShaftView, TimedSpecialColour,
};
use player::health::PlayedFrame;
use render::budget::Placing;
use types::{Pair, Parity, Position};

use crate::intent::SpriteDraw;
use crate::samus_appearance_bridge::body::{HerBody, sprite_draw};
use crate::state::video::NmiBatch;

use super::{Content, Fault, State};
use crate::production::played::Inputs;
use player::PlayerReport;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BodyDraws(pub(super) Vec<(Placing, SpriteDraw)>);

impl BodyDraws {
    fn of(draws: &[BodyDraw]) -> Self {
        Self(draws.iter().map(sprite_draw).collect())
    }

    pub(crate) fn write(&self, batch: &mut NmiBatch) -> Result<(), Fault> {
        for (placing, draw) in &self.0 {
            batch.draw_sprites(*placing, draw).map_err(Fault::Sprites)?;
        }
        Ok(())
    }
}

pub(super) struct DrawFrame {
    pub camera: Position,
    pub parity: Parity,
    pub timed_special_colour: TimedSpecialColour,
}

impl DrawFrame {
    pub(super) fn new(camera: Position, inputs: &Inputs) -> Self {
        Self {
            camera,
            parity: inputs.parity,
            timed_special_colour: inputs.activities
                [player::appearance::Activity::SpecialColourTime]
                .into(),
        }
    }
}

pub(super) struct OrdinaryBodyFrame<'a> {
    pub her: &'a PlayerReport,
    pub health: PlayedFrame,
    pub shaft_picture: ShaftPictureOpportunity,
    pub draw: Option<DrawFrame>,
}

impl State {
    fn rotating_view(&self) -> Option<RotatingView> {
        let view = self.passage.room.entry.view;
        let true = view.affine() else {
            return None;
        };
        let transform = view.transform();
        let [diagonal, cross, ..] = transform.matrix;
        let [x, y] = transform.centre;
        Some(RotatingView {
            pivot: Pair {
                x: core::num::Wrapping(x.cast_unsigned()),
                y: core::num::Wrapping(y.cast_unsigned()),
            },
            view: ShaftView { diagonal, cross },
        })
    }

    pub(super) fn ordinary_fight_body(
        &self,
        frame: OrdinaryBodyFrame<'_>,
        content: &Content,
    ) -> Result<Option<BodyDraws>, Fault> {
        let fight = self.station.stage == Stage::Calm && self.station.ridley.is_some();
        let shaft = shaft_draws_ordinary_body(frame.shaft_picture);
        if !fight && !shaft {
            return Ok(None);
        }
        let (
            Some(_),
            Some(DrawFrame {
                camera,
                parity,
                timed_special_colour,
            }),
        ) = (content.samus_body_art.as_ref(), frame.draw)
        else {
            return Ok(None);
        };
        let chance = OrdinaryBodyDraw {
            protection_while_drawn: frame.health.protection_drawn,
            push_time: frame.her.push_at_draw,
            timed_special_colour,
            finished_frame_parity: parity,
        };
        if !chance.body_drawn() {
            return Ok(Some(BodyDraws::default()));
        }
        let draws = frame
            .her
            .body_drawing(camera, self.rotating_view())
            .picture(&body_content(content))
            .map_err(|missing| Fault::SamusBody(missing.0.figure))?;
        Ok(Some(BodyDraws::of(&draws)))
    }

    pub(super) fn passage_shaft_body(
        &self,
        samus: player::movement::Samus,
        DrawFrame {
            camera,
            parity,
            timed_special_colour,
        }: DrawFrame,
        content: &Content,
    ) -> Result<(Option<BodyDraws>, Option<BodyDraws>), Fault> {
        if content.samus_body_art.is_none() {
            return Ok((None, None));
        }
        let mut her = self.samus.held();
        her.samus = samus;
        let drawing = PassageDrawing {
            body: her.body_drawing(camera, self.rotating_view()),
            flicker: OrdinaryBodyDraw {
                protection_while_drawn: self.health.protection,
                push_time: samus.knockback.time_left,
                timed_special_colour,
                finished_frame_parity: parity,
            },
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
        room_video: &mut RoomVideo,
        body: &BodyDraws,
    ) -> Result<core::ops::Range<usize>, Fault> {
        room_video.begin_ordinary_sprites();
        room_video.append_ordinary_body(body)
    }
}

pub(super) const fn body_content(content: &Content) -> HerBody<'_> {
    HerBody {
        art: content.samus_body_art.as_ref(),
        movement: &content.movement,
    }
}

pub(super) fn publish_suit_colours(
    her: &PlayerReport,
    sets: &render::OwnerSets,
    palette: &mut render::Palettes,
) -> Result<(), Fault> {
    let Some(colours) = her.colours else {
        return Ok(());
    };
    let [_, seen @ ..] = &colours.0;
    palette
        .current
        .lay(sets, render::ColourOwner::Suit, seen)
        .map_err(|_| Fault::Suit)
}

fn shaft_draws_ordinary_body(opportunity: ShaftPictureOpportunity) -> bool {
    let ShaftPictureOpportunity::Prepare(preparation) = opportunity else {
        return false;
    };
    preparation.includes(ShaftPictureOrder::Body(BodyChoice::Ordinary))
}
