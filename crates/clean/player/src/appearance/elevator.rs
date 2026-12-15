use std::collections::BTreeMap;

use crate::pose::{Action, Aim, Gun, Legs, Pose};
use enum_map::{Enum, EnumMap, enum_map};
use types::{Body, Facing, Pair, Side};

use crate::appearance::clip::Step;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StandingLook {
    pub side: Side,
    pub step: Step,
}

impl StandingLook {
    #[must_use]
    pub const fn from_pose(pose: Pose, step: Step) -> Option<Self> {
        if !matches!(
            (pose.body, pose.action, pose.aim, pose.gun, pose.legs),
            (
                Body::Upright,
                Action::Still,
                Aim::Forward,
                Gun::Stowed,
                Legs::Together
            )
        ) {
            return None;
        }
        match pose.facing {
            Facing::Left => Some(Self {
                side: Side::Left,
                step,
            }),
            Facing::Right => Some(Self {
                side: Side::Right,
                step,
            }),
            Facing::Screen => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShaftView {
    pub diagonal: i16,
    pub cross: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ElevatorProjection {
    pub centre: Pair<i32>,
    pub pivot: Pair<i32>,
    pub camera_origin: Pair<i32>,
    pub carried_view: ShaftView,
}

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArtDisplacement(pub i32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenPoint(pub Pair<i64>);

const VIEW_UNIT: i64 = 256;

impl ShaftView {
    #[must_use]
    pub fn project(self, centre: Pair<i64>, pivot: Pair<i64>) -> Pair<i64> {
        let right = centre.x.wrapping_sub(pivot.x);
        let up = pivot.y.wrapping_sub(centre.y);
        let diagonal = i64::from(self.diagonal);
        let cross = i64::from(self.cross);
        let project = |term: i64, pixels| term.wrapping_mul(pixels).div_euclid(VIEW_UNIT);
        Pair {
            x: pivot
                .x
                .wrapping_add(project(diagonal, right))
                .wrapping_add(project(cross, up)),
            y: pivot
                .y
                .wrapping_sub(project(cross.wrapping_neg(), right))
                .wrapping_sub(project(diagonal, up)),
        }
    }
}

impl ElevatorProjection {
    #[must_use]
    pub fn origin(self, displacement: ArtDisplacement) -> ScreenPoint {
        let widen = |pair: Pair<i32>| Pair {
            x: i64::from(pair.x),
            y: i64::from(pair.y),
        };
        let projected = self
            .carried_view
            .project(widen(self.centre), widen(self.pivot));
        ScreenPoint(Pair {
            x: projected.x.wrapping_sub(i64::from(self.camera_origin.x)),
            y: projected
                .y
                .wrapping_sub(i64::from(self.camera_origin.y))
                .wrapping_add(i64::from(displacement.0)),
        })
    }
}

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjectSize {
    Small,
    Large,
}

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObjectStyle {
    pub tile: u16,
    pub palette: u8,
    pub size: ObjectSize,
    pub priority: u8,
    pub flips: Pair<bool>,
}

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct BodyObject<P> {
    pub position: P,
    pub style: ObjectStyle,
}

pub type BodyPiece = BodyObject<Pair<i32>>;
pub type BodyPlacement = BodyObject<ScreenPoint>;

impl BodyPiece {
    fn place(self, origin: ScreenPoint) -> BodyPlacement {
        BodyPlacement {
            position: ScreenPoint(Pair {
                x: origin.0.x.wrapping_add(i64::from(self.position.x)),
                y: origin.0.y.wrapping_add(i64::from(self.position.y)),
            }),
            style: self.style,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum)]
pub enum BodyRow {
    UpperFirst,
    UpperSecond,
    LowerFirst,
    LowerSecond,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct BodyHalf<T> {
    pub pieces: Vec<BodyPiece>,
    pub first_strip: T,
    pub second_strip: Option<T>,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct StandingStepArt<T> {
    pub upper: BodyHalf<T>,
    pub lower: BodyHalf<T>,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct StandingPoseArt<T> {
    pub displacement: ArtDisplacement,
    pub steps: BTreeMap<Step, StandingStepArt<T>>,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct ElevatorArt<T> {
    pub left: StandingPoseArt<T>,
    pub right: StandingPoseArt<T>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElevatorDrawing {
    Locked {
        pose: Pose,
        step: Step,
        projection: ElevatorProjection,
    },
    NoNewDrawing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ElevatorBody<T> {
    pub placements: Vec<BodyPlacement>,
    pub strips: EnumMap<BodyRow, Option<T>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElevatorPictureError {
    UnsupportedPose,
    MissingArt(StandingLook),
}

pub fn elevator_standing_picture<T>(
    drawing: ElevatorDrawing,
    art: &ElevatorArt<T>,
) -> Result<Option<ElevatorBody<&T>>, ElevatorPictureError> {
    let ElevatorDrawing::Locked {
        pose,
        step,
        projection,
    } = drawing
    else {
        return Ok(None);
    };
    let look = StandingLook::from_pose(pose, step).ok_or(ElevatorPictureError::UnsupportedPose)?;
    let pose_art = match look.side {
        Side::Left => &art.left,
        Side::Right => &art.right,
    };
    let step = pose_art
        .steps
        .get(&look.step)
        .ok_or(ElevatorPictureError::MissingArt(look))?;
    let origin = projection.origin(pose_art.displacement);
    Ok(Some(ElevatorBody {
        placements: step
            .upper
            .pieces
            .iter()
            .chain(&step.lower.pieces)
            .map(|piece| piece.place(origin))
            .collect(),
        strips: enum_map! {
            BodyRow::UpperFirst => Some(&step.upper.first_strip),
            BodyRow::UpperSecond => step.upper.second_strip.as_ref(),
            BodyRow::LowerFirst => Some(&step.lower.first_strip),
            BodyRow::LowerSecond => step.lower.second_strip.as_ref(),
        },
    }))
}
