use types::Parity;

use crate::appearance::body::{BodyContent, BodyDraw, BodyDrawing, MissingLook};
use crate::appearance::flicker::{OrdinaryBodyDraw, ProtectionTime, PushTime};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PassageDrawing {
    pub body: BodyDrawing,
    pub protection: ProtectionTime,
    pub push: PushTime,
    pub timed_special_colour: bool,
    pub finished_frame_parity: Parity,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PassageBodies {
    pub ordinary: Option<Vec<BodyDraw>>,
    pub held: Vec<BodyDraw>,
}

impl PassageDrawing {
    pub fn bodies(&self, content: &impl BodyContent) -> Result<PassageBodies, MissingLook> {
        let pieces = self.body.picture(content)?;
        let flicker = OrdinaryBodyDraw {
            protected_while_drawn: self.protection.any_left(),
            push_time_left: self.push.any_left(),
            timed_special_colour: self.timed_special_colour,
            finished_frame_parity: self.finished_frame_parity,
        };
        Ok(PassageBodies {
            ordinary: flicker.body_drawn().then(|| pieces.clone()),
            held: pieces,
        })
    }
}
