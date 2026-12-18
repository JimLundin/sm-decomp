use std::collections::BTreeMap;

use crate::dma::RomWords;
use player::appearance::{ElevatorArt, StepPicture};

use super::{FrameTiles, SamusAssets};

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct StandingArt<Pictures> {
    pub pictures: Pictures,
    pub uploads: BTreeMap<RomWords, Box<[u8]>>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct BodyFrame<Picture> {
    pub picture: Option<Picture>,
    pub tiles: Option<FrameTiles>,
}

pub type Body = SamusAssets<BodyFrame<StepPicture>>;
pub type Standing = StandingArt<ElevatorArt<RomWords>>;
