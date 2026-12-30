use render::NoOwnerSet;
use render::plane::PlaneTransform;
use render::sprite::SpriteFrame;
use types::Pair;

use super::events::SceneEvent;
use super::state::{BackdropFrame, BurstId, DrawingReference, PictureColours};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawSubject {
    LargeAsteroids,
    Burst(BurstId),
    SmallAsteroids,
    Backdrop(BackdropFrame),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceneDrawDescription {
    pub subject: DrawSubject,
    pub drawing: DrawingReference,
    pub place: Pair<i16>,
    pub colours: PictureColours,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OriginOutsideRows {
    pub subject: DrawSubject,
    pub row: i16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublishedPicture {
    pub sprite_frame: SpriteFrame,
    pub plane: PlaneTransform,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExplosionReport {
    pub events: Vec<SceneEvent>,
    pub draws: Vec<SceneDrawDescription>,
    pub picture: Option<PublishedPicture>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExplosionRefusal {
    OriginOutsideRows(OriginOutsideRows),
    InvalidBurstCursor(BurstId),
    DuplicateBurstId(BurstId),
    NoOwnerSet(NoOwnerSet),
}
