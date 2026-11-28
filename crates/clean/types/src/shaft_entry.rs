//! The view and door state room loading leaves as Samus enters or leaves the Ceres shaft.

use serde::{Deserialize, Serialize};

use crate::ceres_shaft::ShaftView;
use crate::{Cell, Look};

/// Spec: `ShaftViewStarts`, `ShaftViewEnds`. The background mode the screen uses below the HUD.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScreenMode {
    /// The ordinary grid of tiles.
    Tiled,
    /// One layer drawn through the matrix and pivot, so it can turn.
    Affine,
}

/// Spec: `ShaftViewStarts`, `ShaftViewEnds`. Whether the display draws the room through its
/// affine transform.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AffineView {
    /// The affine transform is in use.
    Enabled,
    /// The affine transform is off.
    Disabled,
}

/// Spec: `ShaftViewStarts`. A count of screen lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreenLines(pub u16);

/// Spec: `ShaftViewStarts`, `ShaftViewEnds`. How the screen divides between the HUD's mode and
/// the room's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ViewSplit {
    /// The whole screen uses the HUD's tiled mode.
    Unsplit,
    /// This many lines of the HUD's tiled mode at the top, then the room's mode.
    HudAbove(ScreenLines),
}

/// Spec: `ShaftViewStarts`. Which sample of the room's rotation table the rotation stands at.
/// This domain seeds only the centred one; which other sample the rotation has reached is the
/// rotation's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RotationSample {
    /// The centred sample: the shaft upright.
    Centre,
    /// Any sample away from the centre.
    OffCentre,
}

/// Spec: `ShaftViewStarts`. The way the next rotation sample turns the shaft.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RotationDirection {
    /// Toward clockwise rotation.
    Clockwise,
    /// Toward counterclockwise rotation.
    Counterclockwise,
}

/// Spec: `ShaftViewStarts`. Whole turns before the first rotation table sample.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HoldTurns(pub u16);

/// Spec: `ShaftViewStarts`. Where the room's rotation starts from; the rotation owns counting
/// down from the hold once it is enabled.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RotationSeed {
    /// The sample the rotation stands at.
    pub sample: RotationSample,
    /// The way the next sample turns.
    pub next: RotationDirection,
    /// Turns before the first sample.
    pub hold: HoldTurns,
}

/// Spec: `ShaftViewStarts`, `ShaftViewEnds`. The room's view as the display reads it: what the
/// game carries from one turn to the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomView {
    /// The room mode request.
    pub mode: ScreenMode,
    /// Whether the affine view is on.
    pub affine: AffineView,
    /// The matrix and pivot the room requests.
    pub transform: ShaftView,
    /// How the screen divides between the HUD and the room.
    pub split: ViewSplit,
    /// Where the room's rotation starts.
    pub rotation: RotationSeed,
}

/// Spec: `ShaftDoorSeals`. A cell's kind as the room grid holds it. The grid has more kinds
/// than the three this domain names; every other one passes through as the caller gave it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CellKind {
    /// Open to her motion.
    Air,
    /// A doorway.
    Door,
    /// Solid to her motion.
    Solid,
    /// Any other kind the room grid holds, carried unread.
    Other(OtherCellKind),
}

/// Spec: `ShaftDoorSeals`. A kind of cell this domain doesn't name, as an opaque value the
/// caller supplies and gets back unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OtherCellKind(pub u16);

/// Spec: `ShaftDoorSeals`. The number a cell carries alongside its kind, which the kind's own
/// rules read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CellMark(pub u8);

/// Spec: `ShaftDoorSeals`. One cell of the room grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomCell {
    /// Its kind.
    pub kind: CellKind,
    /// Its picture and flips.
    pub look: Look,
    /// Its mark.
    pub mark: CellMark,
}

/// Spec: `ShaftDoorSeals`. The short-lived placement that closes the door, which world blocks
/// read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DoorPlacement {
    /// No placement is pending.
    Absent,
    /// A placement waits for its first block-script turn, anchored at the door's top cell.
    Pending(Cell),
}

/// Spec: `ShaftDoorSeals`. Ask Ceres haze to place a haze in the room; its colour is the haze's
/// own choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaceHaze;
