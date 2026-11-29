use super::super::tests::{rules, state};
use super::passage_lead;
use crate::production::connected::inputs::{CameraFrame, Lead};
use world_camera::{Camera, LeadSetting, Reading, RememberedPosition, ViewPosition};
use world_doors::RoomCall;

/// A camera at `camera`'s view and centre, with `lead` and `last_read` its State.
fn restored(camera: Camera, lead: LeadSetting, last_read: Reading) -> Camera {
    Camera::restore(
        ViewPosition(camera.position()),
        RememberedPosition(camera.seen()),
        camera.vertical_fraction(),
        lead,
        last_read,
    )
}

/// A frame no boss sets a lead in, with time running.
const NO_BOSS: CameraFrame = CameraFrame {
    time_stopped: false,
    lead_set: None,
};

/// Building the next room turns the lead back to ahead; any other call keeps it, and a
/// boss's lead wins over the building (world-camera, `TheLeadSetting`).
#[test]
fn a_passage_building_the_room_turns_the_lead_back_to_ahead() {
    let keep_left = restored(
        state(Vec::new()).camera.0,
        LeadSetting::KeepLeft,
        Reading::default(),
    );
    let built = Some(RoomCall::BuildRoom(types::DoorwayId(0)));
    assert_eq!(
        passage_lead(keep_left, built, NO_BOSS).lead(),
        LeadSetting::Ahead
    );
    for call in [
        None,
        Some(RoomCall::LeaveRoom),
        Some(RoomCall::FetchContents),
    ] {
        assert_eq!(
            passage_lead(keep_left, call, NO_BOSS).lead(),
            LeadSetting::KeepLeft
        );
    }
    let boss = CameraFrame {
        lead_set: Some(Lead::Near),
        ..NO_BOSS
    };
    assert_eq!(
        passage_lead(keep_left, built, boss).lead(),
        LeadSetting::Near
    );
}

/// A frame the pad holds her, the camera reads her as her motion last left her, going
/// backwards and rising, not as standing (world-camera, `HeldFrames`).
#[test]
fn a_held_frame_reads_her_as_her_motion_last_left_her() {
    let mut state = state(Vec::new());
    let last_read = Reading {
        backwards: true,
        rising: true,
    };
    state.camera.0 = restored(state.camera.0, LeadSetting::Ahead, last_read);
    let her = state.samus.held();
    let room = super::room(&state.passage.room.camera).unwrap();
    let camera = state.followed(&room, &her, &her.samus, NO_BOSS, &rules());
    assert_eq!(camera.last_read(), last_read);
}
