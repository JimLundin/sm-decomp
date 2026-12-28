use types::{Flip, Pair};

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArtDisplacement(pub i32);

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjectSize {
    Small,
    Large,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObjectStyle {
    pub tile: u16,
    pub palette: u8,
    pub size: ObjectSize,
    pub priority: u8,
    pub flip: Flip,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct BodyObject<P> {
    pub position: P,
    pub style: ObjectStyle,
}

pub type BodyPiece = BodyObject<Pair<i32>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ChestPiece {
    pub left: i32,
    pub up: i32,
    pub tile: u16,
    pub palette: u8,
    pub priority: u8,
    pub flip: Flip,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StepPicture {
    pub displacement: ArtDisplacement,
    pub upper: Option<Vec<BodyPiece>>,
    pub chest: Option<ChestPiece>,
    pub lower: Option<Vec<BodyPiece>>,
}

#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    serde::Serialize,
    serde::Deserialize,
)]
pub struct TilesId(pub u16);

impl TilesId {
    #[must_use]
    pub fn index(self) -> usize {
        usize::from(self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct FrameTiles {
    pub top: TilesId,
    pub bottom: Option<TilesId>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MountedFrame {
    pub picture: Option<StepPicture>,
    pub tiles: Option<FrameTiles>,
}
