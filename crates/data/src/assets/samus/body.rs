use std::collections::BTreeMap;

use crate::dma::RomWords;
use samus_appearance::{ElevatorArt, StepPicture};

use super::{FrameTiles, SamusAssets};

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Art {
    pub body: SamusAssets<BodyFrame<StepPicture>>,
    pub standing: StandingArt<ElevatorArt<RomWords>>,
}
