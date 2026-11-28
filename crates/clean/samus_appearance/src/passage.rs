//! Her body in a passage's drawing of the return shaft: her held look drawn twice.

use types::Parity;

use crate::body::{BodyContent, BodyDraw, BodyDrawing, MissingLook};
use crate::flicker::{OrdinaryBodyDraw, ProtectionTime, PushTime};

/// Spec: `PassageBody`. A passage frame's shaft drawing: her body as the passage holds it, and
/// what the flicker reads there. A passage frame has no hit, so the push time is the one
/// movement holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PassageDrawing {
    /// Her held look, with her centre, the layer origin and any rotating view.
    pub body: BodyDrawing,
    /// Protection frames left, as Health holds them.
    pub protection: ProtectionTime,
    /// Push frames left, as movement holds them.
    pub push: PushTime,
    /// A special suit colour effect has time left at the draw.
    pub timed_special_colour: bool,
    /// Parity of finished frames at the start of the frame's work.
    pub finished_frame_parity: Parity,
}

/// Spec: `PassageBody`. The two sets of her body pieces a passage's shaft drawing has, each
/// from the same held look. Where each falls among the shaft's sprites is the shaft's own
/// picture order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PassageBodies {
    /// Her ordinary body, where `ProtectionFlicker` draws it.
    pub ordinary: Option<Vec<BodyDraw>>,
    /// Her held body, drawn whatever the flicker decides.
    pub held: Vec<BodyDraw>,
}

impl PassageDrawing {
    /// Spec: `PassageBody`. Her held look gives one set of body pieces (`OrdinaryBodyPicture`);
    /// the drawing has it as her ordinary body when `ProtectionFlicker` draws it, and again as
    /// her held body always.
    ///
    /// # Errors
    ///
    /// `MissingLook` where `content` has no picture for her held look.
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
