use serde::{Deserialize, Serialize};

use crate::Cell;
use crate::ceres_shaft::ShaftView;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScreenMode {
    Tiled,
    Affine,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AffineView {
    Enabled,
    Disabled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreenLines(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ViewSplit {
    Unsplit,
    HudAbove(ScreenLines),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RotationSample {
    Centre,
    OffCentre,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RotationDirection {
    Clockwise,
    Counterclockwise,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HoldTurns(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RotationSeed {
    pub sample: RotationSample,
    pub next: RotationDirection,
    pub hold: HoldTurns,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomView {
    pub mode: ScreenMode,
    pub affine: AffineView,
    pub transform: ShaftView,
    pub split: ViewSplit,
    pub rotation: RotationSeed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DoorPlacement {
    Absent,
    Pending(Cell),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaceHaze;
