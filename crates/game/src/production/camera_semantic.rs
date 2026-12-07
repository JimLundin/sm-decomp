use super::connected::{
    Fault,
    inputs::{CameraFrame, CameraInputs, Lead, Screen},
};
use core::num::Wrapping;
use types::Parts;

pub(super) fn step(
    camera: &mut world_camera::Camera,
    rules: &world_camera::Rules,
    frame: &world_camera::Frame<'_>,
) {
    *camera = camera.step(rules, frame);
}

pub(super) fn follow(
    camera: &mut world_camera::Camera,
    previous: &player::movement::Samus,
    current: &player::movement::Samus,
    outputs: &player::movement::Outcome,
    input: &CameraInputs,
    input_frame: CameraFrame,
    rules: &world_camera::Rules,
) -> Result<(), Fault> {
    if camera.seen() != previous.position {
        return Err(Fault::Camera);
    }
    let [width, height] = input.size;
    let [normal, rising] = input.heights;
    let screens = input
        .screens
        .iter()
        .map(|screen| match screen {
            Screen::Open => types::ScreenKind::Open,
            Screen::Closed => types::ScreenKind::Closed,
            Screen::Short => types::ScreenKind::Short,
        })
        .collect();
    let room = world_camera::Room::new(
        screens,
        types::Pair {
            x: usize::from(width),
            y: usize::from(height),
        },
        world_camera::Heights {
            while_not_rising: Wrapping(normal),
            while_rising: Wrapping(rising),
        },
    )
    .map_err(|_| Fault::Camera)?;
    let frame = world_camera::Frame {
        samus: completed_samus(current, outputs),
        room: &room,
        lead: lead_changes(false, input_frame),
        time_stopped: input_frame.time_stopped,
    };
    step(camera, rules, &frame);
    Ok(())
}

pub(super) fn lead_changes(room_built: bool, frame: CameraFrame) -> world_camera::LeadChanges {
    world_camera::LeadChanges {
        room_built,
        boss_sets: frame.lead_set.map(|lead| match lead {
            Lead::Ahead => world_camera::LeadSetting::Ahead,
            Lead::Left => world_camera::LeadSetting::KeepLeft,
            Lead::Right => world_camera::LeadSetting::KeepRight,
            Lead::Near => world_camera::LeadSetting::Near,
        }),
    }
}

pub(super) fn completed_samus(
    current: &player::movement::Samus,
    outputs: &player::movement::Outcome,
) -> world_camera::Samus {
    world_camera::Samus {
        position: current.position,
        facing: current.pose.facing,
        motion: world_camera::Motion::Runs(world_camera::MotionOutputs {
            placed: outputs
                .placed
                .map(|placed| types::PlacementY(placed.pixel().0)),
            turns: world_camera::TurnsRound {
                skid: outputs.skidding,
                moonwalk: current.pose.action == types::Action::Moonwalking,
                push: current.knockback.push.is_some(),
            },
            leap: current.pose.action == types::Action::Leaping,
            rising: outputs.rising,
        }),
    }
}
