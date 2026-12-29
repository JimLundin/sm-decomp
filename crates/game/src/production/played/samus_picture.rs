use actors::population::stage::Stage;
use actors::shaft::picture::{BodyChoice, ShaftPictureOpportunity, ShaftPictureOrder};
use core::num::Wrapping;
use player::appearance::{
    BodyContent, BodyDraw, BodyLook, Figure, MissingLook, MountedFrame, OrdinaryBodyDraw,
    PassageBodies, PassageDrawing, RotatingView, ShaftView, TimedSpecialColour,
};
use types::{Pair, Parity, Position};

use super::{Content, Fault, State};
use crate::production::played::Inputs;
use player::PlayerReport;

impl BodyContent for Content {
    fn mounted_frame(&self, &look: &BodyLook) -> Option<&MountedFrame> {
        self.appearance.frame(look)
    }

    fn half_height(&self, figure: &Figure) -> Option<u16> {
        self.movement.radius(figure.pose).map(
            |Pair {
                 y: Wrapping(half), ..
             }| half,
        )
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
            timed_special_colour: TimedSpecialColour::during(&inputs.activities),
        }
    }
}

pub(super) struct OrdinaryBodyFrame {
    pub protection: player::health::ProtectionFrames,
    pub shaft_picture: ShaftPictureOpportunity,
    pub draw: Option<DrawFrame>,
}

impl State {
    const fn rotating_view(&self) -> Option<RotatingView> {
        let view = self.passage.room.entry.view;
        let true = view.is_affine() else {
            return None;
        };
        let transform = view.room.transform;
        let [diagonal, cross, ..] = transform.matrix;
        Some(RotatingView {
            pivot: transform.pivot,
            view: ShaftView { diagonal, cross },
        })
    }

    pub(super) fn ordinary_fight_body(
        &self,
        her: &PlayerReport,
        frame: OrdinaryBodyFrame,
        content: &Content,
    ) -> Result<Option<Vec<BodyDraw>>, Fault> {
        if self.station.stage == Stage::Calm && self.station.actors.ridley().is_some()
            || has_ordinary_body(frame.shaft_picture)
        {
            self.ordinary_body(her, frame, content)
        } else {
            Ok(None)
        }
    }

    fn ordinary_body(
        &self,
        her: &PlayerReport,
        frame: OrdinaryBodyFrame,
        content: &Content,
    ) -> Result<Option<Vec<BodyDraw>>, Fault> {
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
            protection_while_drawn: frame.protection,
            push_time: her.push_at_draw,
            timed_special_colour,
            finished_frame_parity: parity,
        };
        if chance.is_body_drawn() {
            let draws = her
                .body_drawing(camera, self.rotating_view())
                .picture(content)
                .map_err(|MissingLook(look)| Fault::SamusBody(look.figure))?;
            Ok(Some(draws))
        } else {
            Ok(Some(Vec::new()))
        }
    }

    pub(super) fn passage_shaft_body(
        &self,
        samus: player::movement::Samus,
        frame: DrawFrame,
        content: &Content,
    ) -> Result<Option<PassageBodies>, Fault> {
        content
            .samus_uploads
            .as_ref()
            .map(|_| self.passage_bodies(samus, frame, content))
            .transpose()
    }

    fn passage_bodies(
        &self,
        samus: player::movement::Samus,
        DrawFrame {
            camera,
            parity,
            timed_special_colour,
        }: DrawFrame,
        content: &Content,
    ) -> Result<PassageBodies, Fault> {
        let her = PlayerReport {
            samus,
            ..self.samus.held()
        };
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
            .map_err(|MissingLook(look)| Fault::SamusBody(look.figure))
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
    let render::SeenColours(seen) = colours.seen();
    palette
        .current
        .lay(sets, render::ColourOwner::Suit, &seen)
        .map_err(|_| Fault::Suit)
}

fn has_ordinary_body(opportunity: ShaftPictureOpportunity) -> bool {
    let ShaftPictureOpportunity::Prepare(preparation) = opportunity else {
        return false;
    };
    preparation.has_order(ShaftPictureOrder::Body(BodyChoice::Ordinary))
}
