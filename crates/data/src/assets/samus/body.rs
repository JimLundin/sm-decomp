use std::collections::BTreeMap;

use crate::dma::RomWords;

use super::FrameTiles;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StandingArt<Pictures> {
    pub pictures: Pictures,
    pub uploads: BTreeMap<RomWords, Box<[u8]>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BodyFrame<Picture> {
    pub picture: Option<Picture>,
    pub tiles: Option<FrameTiles>,
}
