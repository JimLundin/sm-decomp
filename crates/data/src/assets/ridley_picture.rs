use crate::spritemap::{ExtendedMap, Spritemap};

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct BodyLooks {
    pub rest: Vec<ExtendedMap>,
    pub open: Vec<ExtendedMap>,
    pub wide: Vec<ExtendedMap>,
    pub takeoff1: Vec<ExtendedMap>,
    pub takeoff2: Vec<ExtendedMap>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Art {
    pub baby: [Spritemap; 3],
    pub wings: [[Spritemap; 10]; 2],
    pub links: [Spritemap; 3],
    pub tip: [Spritemap; 16],
    pub left: BodyLooks,
    pub right: BodyLooks,
    pub front: Vec<ExtendedMap>,
    pub attached_door: Spritemap,
}
