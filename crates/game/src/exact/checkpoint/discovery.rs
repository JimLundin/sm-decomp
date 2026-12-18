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
