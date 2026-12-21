use actors::bosses::ridley::art::{BodyPart, RidleyArt};
use actors::bosses::ridley::baby::BabyProgram;
use actors::bosses::ridley::picture_program::RidleyPictures;
use actors::bosses::ridley::roar::RidleyLook;
use enum_map::EnumMap;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Art {
    pub baby_program: BabyProgram,
    pub pictures: RidleyPictures,
    pub ordinary: RidleyArt,
    pub right: EnumMap<RidleyLook, Vec<BodyPart>>,
    pub front: Vec<BodyPart>,
}
