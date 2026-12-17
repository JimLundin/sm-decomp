use super::CameraFrame;
use camera::{Camera, LeadChanges};
use rooms::doors::Report;

pub(super) fn follow(
    camera: Camera,
    rules: &camera::Rules,
    frame: &camera::Frame<'_>,
) -> Result<Camera, super::Fault> {
    super::super::systems::FrameWork::camera(camera, rules, frame)
        .map_err(|_| super::Fault::CameraTurn)
}

pub(super) fn passage_lead(camera: Camera, doors: &Report, inputs: CameraFrame) -> Camera {
    camera.change_lead(LeadChanges {
        room_build: doors.load.is_some().into(),
        boss_sets: inputs.lead_set,
    })
}

#[cfg(test)]
mod tests;
