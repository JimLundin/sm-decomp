use super::super::CameraFrame;
use super::super::tests::{rules, state};
use super::passage_lead;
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
fn a_passage_loading_the_room_turns_the_lead_back_to_ahead() {
    let keep_left = restored(
        state(Vec::new()).camera,
        LeadSetting::KeepLeft,
        Reading::default(),
    );
    let mut doors = rooms::doors::Report::play();
    doors.load = Some(data::assets::world::doorways::FALLING_TILE_TO_ELEVATOR);
    assert_eq!(
        passage_lead(keep_left, &doors, NO_BOSS).lead(),
        LeadSetting::Ahead
    );
    assert_eq!(
        passage_lead(keep_left, &rooms::doors::Report::play(), NO_BOSS).lead(),
        LeadSetting::KeepLeft
    );
    let boss = CameraFrame {
        lead_set: Some(camera::LeadSetting::Near),
        ..NO_BOSS
    };
    assert_eq!(
        passage_lead(keep_left, &doors, boss).lead(),
        LeadSetting::Near
    );
}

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
    let frame =
        crate::production::camera_semantic::frame(&her.samus, her.outcome.as_ref(), &room, NO_BOSS);
    let camera = state.camera.step(&rules().camera, &frame);
    assert_eq!(camera.last_read(), last_read);
}
