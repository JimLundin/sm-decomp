use crate::intent::SpriteDraw;
use actors::clock::Participation;
use scenes::discovery::DiscoveryReply;

#[derive(serde::Serialize, serde::Deserialize)]
enum DrawGroup {
    Encounter(SpriteDraw),
    Room,
}

#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct Publication {
    room: Participation,
    sounds: Vec<sound::EffectOffer>,
    reply: DiscoveryReply,
    groups: Option<Vec<DrawGroup>>,
}
