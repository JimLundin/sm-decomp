use crate::appearance::body::{BodyContent, BodyDraw, BodyDrawing, MissingLook};
use crate::appearance::flicker::OrdinaryBodyDraw;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PassageDrawing {
    pub body: BodyDrawing,
    pub flicker: OrdinaryBodyDraw,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PassageBodies {
    pub ordinary: Option<Vec<BodyDraw>>,
    pub held: Vec<BodyDraw>,
}

impl PassageDrawing {
    pub fn bodies(&self, content: &impl BodyContent) -> Result<PassageBodies, MissingLook> {
        let pieces = self.body.picture(content)?;
        Ok(PassageBodies {
            ordinary: if self.flicker.body_drawn() {
                Some(pieces.clone())
            } else {
                None
            },
            held: pieces,
        })
    }
}
