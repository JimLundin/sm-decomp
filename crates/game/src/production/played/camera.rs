use super::Rules;
use crate::production::camera_semantic;
use crate::production::connected::inputs::CameraFrame;
use camera::Camera;
use player::PlayerReport;

impl super::State {
    pub(super) fn followed(
        &self,
        room: &camera::Room,
        her: &PlayerReport,
        samus: &player::movement::Samus,
        inputs: CameraFrame,
        rules: &Rules,
    ) -> Camera {
        let mut camera = self.camera;
        camera_semantic::step(
            &mut camera,
            rules.camera.get(),
            &camera::Frame {
                samus: seen(her, samus),
                room,
                lead: camera_semantic::lead_changes(false, inputs),
                time_stopped: inputs.time_stopped,
            },
        );
        camera
    }
}

fn seen(her: &PlayerReport, samus: &player::movement::Samus) -> camera::Samus {
    her.outcome.as_ref().map_or(
        camera::Samus {
            position: samus.position,
            facing: samus.pose.facing,
            motion: camera::Motion::Held,
        },
        |outcome| camera_semantic::completed_samus(samus, outcome),
    )
}

pub(super) fn passage_lead(
    camera: Camera,
    call: Option<rooms::doors::RoomCall>,
    inputs: CameraFrame,
) -> Camera {
    camera.change_lead(camera_semantic::lead_changes(
        matches!(call, Some(rooms::doors::RoomCall::BuildRoom(_))),
        inputs,
    ))
}

#[cfg(test)]
mod tests;
