use super::connected::{
    Fault,
    inputs::{CameraFrame, CameraInputs},
};
use core::num::Wrapping;
use types::Parts;

pub(super) fn checked_room(
    camera: camera::Camera,
    previous: types::Position,
    input: &CameraInputs,
) -> Result<camera::Room, Fault> {
    if camera.seen() != previous {
        return Err(Fault::Camera);
    }
    let [width, height] = input.size;
    let [normal, rising] = input.heights;
    camera::Room::new(
        input.screens.clone(),
        types::Pair {
            x: usize::from(width),
            y: usize::from(height),
        },
        camera::Heights {
            while_not_rising: Wrapping(normal),
            while_rising: Wrapping(rising),
        },
    )
    .map_err(|_| Fault::Camera)
}

pub(super) fn frame<'a>(
    current: &player::movement::Samus,
    outcome: Option<&player::movement::Outcome>,
    room: &'a camera::Room,
    inputs: CameraFrame,
) -> camera::Frame<'a> {
    let reported = outcome.map(|outcome| completed_motion(current, outcome));
    camera::Frame {
        samus: camera::Samus {
            position: current.position,
            facing: current.pose.facing,
            motion: reported.unwrap_or(camera::Motion::Held),
        },
        room,
        lead: camera::LeadChanges {
            room_built: false,
            boss_sets: inputs.lead_set,
        },
        time_stopped: inputs.time_stopped,
    }
}

fn completed_motion(
    current: &player::movement::Samus,
    outputs: &player::movement::Outcome,
) -> camera::Motion {
    camera::Motion::Runs(camera::MotionOutputs {
        placed: outputs
            .placed
            .map(|placed| camera::PlacementY(placed.pixel().0)),
        turns: camera::TurnsRound {
            skid: outputs.skidding,
            moonwalk: current.pose.action == player::pose::Action::Moonwalking,
            push: current.knockback.push.is_some(),
        },
        leap: current.pose.action == player::pose::Action::Leaping,
        rising: outputs.rising,
    })
}
