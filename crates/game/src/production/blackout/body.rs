use core::num::Wrapping;
use player::appearance::{
    ElevatorDrawing, ElevatorPictureError, ElevatorProjection, ShaftView, Step,
    elevator_standing_picture,
};
use player::pose::Pose;
use types::{Pair, Parts, Position};

use crate::state::video::NmiBatch;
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
    pub fn from_locked(
        samus: &player::State,
        camera: Position,
        view: types::ceres_shaft::ShaftView,
    ) -> Self {
        let [diagonal, cross, ..] = view.matrix;
        let Pair {
            x: Wrapping(pivot_x),
            y: Wrapping(pivot_y),
        } = view.pivot;
        Self {
            pose: samus.movement.pose,
            step: samus.appearance.animation.progress.step(),
            projection: ElevatorProjection {
                centre: whole_pixels(samus.movement.position),
                pivot: Pair {
                    x: i32::from(pivot_x.cast_signed()),
                    y: i32::from(pivot_y.cast_signed()),
                },
                camera_origin: whole_pixels(camera),
                carried_view: ShaftView { diagonal, cross },
            },
        }
    }
}

fn whole_pixels(at: Position) -> Pair<i32> {
    let Wrapping(x) = at.x.pixel();
    let Wrapping(y) = at.y.pixel();
    Pair {
        x: i32::from(x),
        y: i32::from(y),
    }
}

pub(crate) fn prepare(
    batch: &mut NmiBatch,
    (table, cursor): (
        &mut render::sprite::SpriteTable,
        &mut render::budget::Cursor,
    ),
    frame: StandingFrame,
    art: &Standing,
) -> Result<(), Fault> {
    crate::exact::encode::standing::queue(batch, table, cursor, request(frame, art)?)
}

pub(crate) fn request(
    frame: StandingFrame,
    art: &Standing,
) -> Result<crate::exact::encode::standing::StandingRequest, Fault> {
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
    crate::exact::encode::standing::request(&body, art)
}
