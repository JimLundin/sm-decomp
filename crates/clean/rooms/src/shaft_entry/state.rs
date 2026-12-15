use serde::{Deserialize, Serialize};

use types::Cell;
use types::ceres_shaft::ShaftView;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScreenMode {
    Tiled,
    Affine,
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

types::stored_choice!(RotationDirection, false => Clockwise, true => Counterclockwise);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HoldTurns(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RotationSeed {
    pub sample: RotationSample,
    pub next: RotationDirection,
    pub hold: HoldTurns,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "bool", into = "bool")]
pub enum AffineView {
    Off,
    On,
}

impl AffineView {
    #[must_use]
    pub const fn is_on(self) -> bool {
        matches!(self, Self::On)
    }
}

types::stored_choice!(AffineView, false => Off, true => On);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomView {
    pub mode: ScreenMode,
    pub affine: AffineView,
    pub transform: ShaftView,
    pub split: ViewSplit,
    pub rotation: RotationSeed,
}

impl RoomView {
    #[must_use]
    pub const fn has_split(self) -> bool {
        matches!(self.split, ViewSplit::HudAbove(_))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DoorPlacement {
    Absent,
    Pending(Cell),
}
