use player::appearance::{
    ElevatorDrawing, ElevatorPictureError, ElevatorProjection, ShaftView, Step,
    elevator_standing_picture,
};
use player::pose::Pose;
use types::{Pair, Parts as _, Position};

use crate::state::video::{Mode7, NmiBatch};
use data::assets::samus::body::Standing;

use super::Fault;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StandingFrame {
    pub pose: Pose,
    pub step: Step,
    pub projection: ElevatorProjection,
}

impl StandingFrame {
    #[must_use]
    pub fn from_locked(samus: &player::State, camera: Position, view: Mode7) -> Self {
        let point = |at: Position| Pair {
            x: i32::from(at.x.pixel().0),
            y: i32::from(at.y.pixel().0),
        };
        let [diagonal, cross, ..] = view.matrix;
        let [pivot_x, pivot_y] = view.centre;
        Self {
            pose: samus.movement.pose,
            step: samus.appearance.animation.progress.step(),
            projection: ElevatorProjection {
                centre: point(samus.movement.position),
                pivot: Pair {
                    x: i32::from(pivot_x),
                    y: i32::from(pivot_y),
                },
                camera_origin: point(camera),
                carried_view: ShaftView { diagonal, cross },
            },
        }
    }
}

pub(crate) fn prepare(
    batch: &mut NmiBatch,
    frame: StandingFrame,
    art: &Standing,
) -> Result<(), Fault> {
    let body = elevator_standing_picture(
        ElevatorDrawing::Locked {
            pose: frame.pose,
            step: frame.step,
            projection: frame.projection,
        },
        &art.pictures,
    )
    .map_err(|error| match error {
        ElevatorPictureError::UnsupportedPose => Fault::StandingPose,
        ElevatorPictureError::MissingArt(_) => Fault::StandingArt,
    })?
    .ok_or(Fault::StandingPicture)?;
    crate::exact::encode::standing::queue(batch, &body, art)
}
