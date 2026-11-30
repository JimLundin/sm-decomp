//! Samus's body art in the appearance model's picture format.

use std::collections::BTreeMap;

use crate::dma::RomWords;

use super::FrameTiles;

/// Content for the locked standing picture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StandingArt<Pictures> {
    /// Standing pictures for both sides.
    pub pictures: Pictures,
    /// The imported bytes for each strip. The key reproduces the held DMA descriptor.
    pub uploads: BTreeMap<RomWords, Box<[u8]>>,
}

/// An ordinary body picture and the strips uploaded with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BodyFrame<Picture> {
    /// The picture, if its sprite maps are available.
    pub picture: Option<Picture>,
    /// The graphics the corresponding art frame uploads.
    pub tiles: Option<FrameTiles>,
}
