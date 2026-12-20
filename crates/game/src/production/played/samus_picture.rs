use actors::population::stage::Stage;
use actors::shaft::picture::{BodyChoice, ShaftPictureOpportunity, ShaftPictureOrder};
use player::appearance::{
    BodyContent, BodyDraw, BodyLook, Figure, MountedFrame, OrdinaryBodyDraw, PassageBodies,
    PassageDrawing, RotatingView, ShaftView, TimedSpecialColour,
};
use player::health::PlayedFrame;
use types::{Pair, Parity, Position};

use super::{Content, Fault, State};
use crate::production::played::Inputs;
use player::PlayerReport;

impl BodyContent for Content {
    fn mounted_frame(&self, look: &BodyLook) -> Option<&MountedFrame> {
        self.appearance.frame(*look)
    }

    fn half_height(&self, figure: &Figure) -> Option<u16> {
        self.movement.radius(figure.pose).map(|radius| radius.y.0)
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
    ) -> Result<Option<Vec<BodyDraw>>, Fault> {
        let fight = self.station.stage == Stage::Calm && self.station.actors.ridley().is_some();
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
        ) = (content.samus_uploads.as_ref(), frame.draw)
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
            return Ok(Some(Vec::new()));
        }
        let draws = frame
            .her
            .body_drawing(camera, self.rotating_view())
            .picture(content)
            .map_err(|missing| Fault::SamusBody(missing.0.figure))?;
        Ok(Some(draws))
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
    ) -> Result<Option<PassageBodies>, Fault> {
        if content.samus_uploads.is_none() {
            return Ok(None);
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
        drawing
            .bodies(content)
            .map(Some)
            .map_err(|missing| Fault::SamusBody(missing.0.figure))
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
    palette
        .current
        .lay(sets, render::ColourOwner::Suit, &colours.seen().0)
        .map_err(|_| Fault::Suit)
}

fn shaft_draws_ordinary_body(opportunity: ShaftPictureOpportunity) -> bool {
    let ShaftPictureOpportunity::Prepare(preparation) = opportunity else {
        return false;
    };
    preparation.includes(ShaftPictureOrder::Body(BodyChoice::Ordinary))
}
