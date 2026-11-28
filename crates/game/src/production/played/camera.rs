//! The camera following her through a frame of play, and moved by a passage.

use super::samus::Her;
use super::{Fault, Rules};
use crate::production::camera_semantic;
use crate::production::connected::inputs::{CameraFrame, CameraInputs, Screen};
use core::num::Wrapping;
use types::{Pair, Parts, Px};
use world_camera::{Camera, RememberedPosition, ViewPosition};

impl super::State {
    /// The camera after following her through a frame of play in `room`: `her` frame, with
    /// `samus` as the frame leaves her.
    pub(super) fn followed(
        &self,
        room: &world_camera::Room,
        her: &Her,
        samus: &samus_movement::Samus,
        inputs: CameraFrame,
        rules: &Rules,
    ) -> Camera {
        let mut camera = self.camera.0;
        camera_semantic::step(
            &mut camera,
            rules.camera.get(),
            &world_camera::Frame {
                samus: seen(her, samus),
                room,
                // A frame of play builds no room: only a passage's does.
                lead: camera_semantic::lead_changes(false, inputs),
                time_stopped: inputs.time_stopped,
            },
        );
        camera
    }
}

/// The camera after a passage's frame moves the view to `view` and where it last saw her to the
/// pixels `seen`, keeping the subpixels it had.
pub(super) fn passed(camera: Camera, view: types::Position, seen: Pair<Px>) -> Camera {
    let kept = camera.seen();
    camera
        .with_view(ViewPosition(view))
        .with_remembered(RememberedPosition(Pair {
            x: types::fixed(seen.x, kept.x.sub()),
            y: types::fixed(seen.y, kept.y.sub()),
        }))
}

/// What the camera reads of her, at `samus` as the frame leaves her: while the pad holds her
/// her motion doesn't run.
fn seen(her: &Her, samus: &samus_movement::Samus) -> world_camera::Samus {
    her.outcome.as_ref().map_or(
        world_camera::Samus {
            position: samus.position,
            facing: samus.pose.facing,
            motion: world_camera::Motion::Held,
        },
        |outcome| camera_semantic::completed_samus(samus, outcome),
    )
}

/// The camera after a passage's frame changes its lead setting: building the next room when the
/// doors' `call` asks for it, and the lead the scoped case observes a boss set.
pub(super) fn passage_lead(
    camera: Camera,
    call: Option<world_doors::RoomCall>,
    inputs: CameraFrame,
) -> Camera {
    camera.change_lead(camera_semantic::lead_changes(
        matches!(call, Some(world_doors::RoomCall::BuildRoom(_))),
        inputs,
    ))
}

/// The camera's room, from her room's screens, size and scrollers.
pub(super) fn room(input: &CameraInputs) -> Result<world_camera::Room, Fault> {
    let [width, height] = input.size;
    let [normal, rising] = input.heights;
    world_camera::Room::new(
        input
            .screens
            .iter()
            .map(|screen| match screen {
                Screen::Open => types::ScreenKind::Open,
                Screen::Closed => types::ScreenKind::Closed,
                Screen::Short => types::ScreenKind::Short,
            })
            .collect(),
        types::Pair {
            x: usize::from(width),
            y: usize::from(height),
        },
        world_camera::Heights {
            while_not_rising: Wrapping(normal),
            while_rising: Wrapping(rising),
        },
    )
    .map_err(|_| Fault::CameraRoom)
}

#[cfg(test)]
mod tests {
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
}
