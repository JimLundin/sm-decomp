use super::CameraFrame;
use camera::{Camera, LeadChanges};
use rooms::doors::Report;

pub(super) fn passage_lead(camera: Camera, doors: &Report, inputs: CameraFrame) -> Camera {
    camera.change_lead(LeadChanges {
        room_build: doors.load.is_some().into(),
        boss_sets: inputs.lead_set,
    })
}

#[cfg(test)]
mod tests;
