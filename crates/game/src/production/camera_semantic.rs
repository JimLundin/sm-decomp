use super::connected::{
    Fault,
    inputs::{CameraFrame, CameraInputs},
};
use core::num::Wrapping;
use types::Parts;

pub(super) fn follow(
    camera: &mut camera::Camera,
    previous: &player::movement::Samus,
    current: &player::movement::Samus,
    outputs: &player::movement::Outcome,
    input: &CameraInputs,
    input_frame: CameraFrame,
    rules: &camera::Rules,
) -> Result<(), Fault> {
    if camera.seen() != previous.position {
        return Err(Fault::Camera);
    }
    let [width, height] = input.size;
    let [normal, rising] = input.heights;
    let room = camera::Room::new(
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
    .map_err(|_| Fault::Camera)?;
    let frame = camera::Frame {
        samus: completed_samus(current, outputs),
        room: &room,
        lead: lead_changes(false, input_frame),
        time_stopped: input_frame.time_stopped,
    };
    *camera = camera.step(rules, &frame);
    Ok(())
}

pub(super) const fn lead_changes(room_built: bool, frame: CameraFrame) -> camera::LeadChanges {
    camera::LeadChanges {
        room_built,
        boss_sets: frame.lead_set,
    }
}

pub(super) fn completed_samus(
    current: &player::movement::Samus,
    outputs: &player::movement::Outcome,
) -> camera::Samus {
    camera::Samus {
        position: current.position,
        facing: current.pose.facing,
        motion: camera::Motion::Runs(camera::MotionOutputs {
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
        }),
    }
}
