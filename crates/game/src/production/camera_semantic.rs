use super::played::CameraFrame;
use types::Parts;

pub(super) fn subject(
    current: &player::movement::Samus,
    outcome: Option<&player::movement::Outcome>,
) -> camera::Samus {
    let reported = outcome.map(|outcome| completed_motion(current, outcome));
    camera::Samus {
        position: current.position,
        facing: current.pose.facing,
        motion: reported.unwrap_or(camera::Motion::Held),
    }
}

pub(super) const fn frame(
    samus: camera::Samus,
    room: &camera::Room,
    inputs: CameraFrame,
) -> camera::Frame<'_> {
    camera::Frame {
        samus,
        room,
        lead: camera::LeadChanges {
            room_build: camera::RoomBuild::Unchanged,
            boss_sets: inputs.lead_set,
        },
        time: inputs.time,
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
            skid: outputs.is_skidding().into(),
            moonwalk: (current.pose.action == player::pose::Action::Moonwalking).into(),
            push: current.knockback.push.is_some().into(),
        },
        leap: (current.pose.action == player::pose::Action::Leaping).into(),
        ascent: outputs.is_rising().into(),
    })
}

pub(super) fn step(state: &mut camera::Camera, rules: &camera::Rules, frame: &camera::Frame<'_>) {
    *state = state.step(rules, frame);
}
