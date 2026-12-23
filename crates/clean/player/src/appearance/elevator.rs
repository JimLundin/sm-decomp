use std::collections::BTreeMap;

use crate::pose::{Action, Aim, Body, Gun, Legs, Pose};
use enum_map::{Enum, EnumMap, enum_map};
use types::{Facing, Pair, Side};

use crate::appearance::art::{ArtDisplacement, BodyObject, BodyPiece};
use crate::appearance::clip::Step;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StandingLook {
    pub side: Side,
    pub step: Step,
}

impl StandingLook {
    #[must_use]
    pub const fn pose(side: Side) -> Pose {
        let facing = match side {
            Side::Left => Facing::Left,
            Side::Right => Facing::Right,
        };
        Pose {
            body: Body::Upright,
            action: Action::Still,
            facing,
            aim: Aim::Forward,
            gun: Gun::Stowed,
            legs: Legs::Together,
        }
    }

    #[must_use]
    pub fn from_pose(pose: Pose, step: Step) -> Option<Self> {
        let side = Side::of(pose.facing);
        if pose == Self::pose(side) {
            Some(Self { side, step })
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ShaftView {
    pub diagonal: i16,
    pub cross: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ElevatorProjection {
    pub centre: Pair<i32>,
    pub pivot: Pair<i32>,
    pub camera_origin: Pair<i32>,
    pub carried_view: ShaftView,
}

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
        let ArtDisplacement(vertical_offset) = displacement;
        ScreenPoint(Pair {
            x: projected.x.wrapping_sub(i64::from(self.camera_origin.x)),
            y: projected
                .y
                .wrapping_sub(i64::from(self.camera_origin.y))
                .wrapping_add(i64::from(vertical_offset)),
        })
    }
}

pub type BodyPlacement = BodyObject<ScreenPoint>;

impl BodyPiece {
    fn place(self, ScreenPoint(origin): ScreenPoint) -> BodyPlacement {
        BodyPlacement {
            position: ScreenPoint(Pair {
                x: origin.x.wrapping_add(i64::from(self.position.x)),
                y: origin.y.wrapping_add(i64::from(self.position.y)),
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

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct BodyHalf<T> {
    pub pieces: Vec<BodyPiece>,
    pub first_strip: T,
    pub second_strip: Option<T>,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct StandingStepArt<T> {
    pub upper: BodyHalf<T>,
    pub lower: BodyHalf<T>,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct StandingPoseArt<T> {
    pub displacement: ArtDisplacement,
    pub steps: BTreeMap<Step, StandingStepArt<T>>,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq, serde::Deserialize)]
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
    let art_step = pose_art
        .steps
        .get(&look.step)
        .ok_or(ElevatorPictureError::MissingArt(look))?;
    let origin = projection.origin(pose_art.displacement);
    Ok(Some(ElevatorBody {
        placements: art_step
            .upper
            .pieces
            .iter()
            .chain(&art_step.lower.pieces)
            .map(|piece| piece.place(origin))
            .collect(),
        strips: enum_map! {
            BodyRow::UpperFirst => Some(&art_step.upper.first_strip),
            BodyRow::UpperSecond => art_step.upper.second_strip.as_ref(),
            BodyRow::LowerFirst => Some(&art_step.lower.first_strip),
            BodyRow::LowerSecond => art_step.lower.second_strip.as_ref(),
        },
    }))
}
