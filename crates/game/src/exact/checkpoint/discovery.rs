use crate::intent::SpriteDraw;
use actors::actor::Participation;
use scenes::discovery::{DiscoveryReply, scene::SoundOffer};

#[derive(serde::Serialize, serde::Deserialize)]
enum DrawGroup {
    Encounter(SpriteDraw),
    Room,
}

#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct Publication {
    room: Participation,
    sounds: Vec<SoundOffer>,
    reply: DiscoveryReply,
    groups: Option<Vec<DrawGroup>>,
}

#[cfg(test)]
impl Publication {
    pub(crate) fn sample() -> Self {
        Self {
            room: Participation::Ran,
            sounds: Vec::new(),
            reply: DiscoveryReply::Playing,
            groups: Some(vec![
                DrawGroup::Encounter(SpriteDraw::default()),
                DrawGroup::Room,
            ]),
        }
    }
}
