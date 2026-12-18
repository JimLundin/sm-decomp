use super::super::CameraFrame;
use super::super::tests::{rules, state};
use camera::{Ascent, Camera, LeadSetting, Reading, RememberedPosition, Travel, ViewPosition};

fn restored(camera: Camera, lead: LeadSetting, last_read: Reading) -> Camera {
    Camera::restore(
        ViewPosition(camera.position()),
        RememberedPosition(camera.seen()),
        camera.vertical_fraction(),
        lead,
    )
    .with_reading(last_read)
}

const NO_BOSS: CameraFrame = CameraFrame {
    time: ::camera::CameraTime::Running,
    lead_set: None,
};

#[test]
fn a_held_frame_reads_her_as_her_motion_last_left_her() {
    let mut state = state(Vec::new());
    let last_read = Reading {
        travel: Travel::Backwards,
        ascent: Ascent::Rising,
    };
    state.camera = restored(state.camera, LeadSetting::Ahead, last_read);
    let her = state.samus.held();
    let room = state.passage.room.camera.clone();
    let subject = crate::production::camera_semantic::subject(&her.samus, her.outcome.as_ref());
    let frame = crate::production::camera_semantic::frame(subject, &room, NO_BOSS);
    let camera = state.camera.step(&rules().camera, &frame);
    assert_eq!(camera.last_read(), last_read);
}
