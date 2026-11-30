use samus_appearance::{Clip, Figure, Paces};
use serde::{Deserialize, Serialize};
use types::{FiringDirection, Pose, Radius};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PoseContent {
    pub pose: Pose,
    pub radius: Radius,
    pub cannon_heading: Option<FiringDirection>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FigureClip {
    pub figure: Figure,
    pub clip: Clip,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Motion {
    pub poses: Vec<PoseContent>,
    pub figures: Vec<FigureClip>,
    pub paces: Paces,
}
