use super::{Action, Aim, Body, Pose, Start, Step, start_of};
use crate::pose::tests::every_pose;

#[test]
fn looking_up_after_a_turn_starts_from_the_first_step() {
    for from in every_pose().into_iter().filter(|pose| pose.aim == Aim::Up) {
        let takes = Pose {
            body: Body::Upright,
            action: Action::Still,
            ..from
        };
        assert!(matches!(start_of(from, takes), Start::At(step) if step == expected(from.action)));
    }
}

fn expected(action: Action) -> Step {
    if matches!(action, Action::Turning(_)) {
        Step::FIRST
    } else {
        Step::SECOND
    }
}
