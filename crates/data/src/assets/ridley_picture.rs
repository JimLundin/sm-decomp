use actors::bosses::ridley::art::{BodyPart, RidleyArt};
use actors::bosses::ridley::roar::RidleyLook;
use enum_map::EnumMap;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Art {
    pub ordinary: RidleyArt,
    pub right: EnumMap<RidleyLook, Vec<BodyPart>>,
    pub front: Vec<BodyPart>,
}
