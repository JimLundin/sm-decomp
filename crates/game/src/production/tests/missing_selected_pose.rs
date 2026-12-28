use super::super::{
    ProductionFault, Unsupported,
    tests::{empty_world, movement, movement_frame, stimuli},
};
use super::{Context, Identity};
use std::sync::Arc;

#[test]
fn missing_selected_body_refuses_after_an_actual_pose_transition() {
    let super::super::tests::MovementFixture {
        mut production,
        content: mut candidate,
        rules,
    } = movement();
    let mut control = production.clone();
    let world = empty_world();
    let current_world = &world;
    let input = || {
        movement_frame(
            super::super::MovementInputs {
                pad: types::button::UP,
                ..stimuli()
            },
            current_world,
        )
    };
    let _ = control.advance(input()).unwrap();
    let before = production.world().movement.as_ref().unwrap();
    let after = control.world().movement.as_ref().unwrap();
    let initial = before.pose;
    let selected = after.pose;
    assert_eq!(
        selected,
        player::pose::Pose {
            aim: player::pose::Aim::Up,
            ..initial
        }
    );

    let content = &mut candidate;
    let movement = content.movement.as_mut().unwrap();
    let remaining = data::assets::samus::map::MAP
        .iter()
        .filter(|entry| entry.key != selected)
        .map(|entry| movement.pose(entry.key).copied().unwrap())
        .collect();
    movement.poses = super::MovementPoses::new(remaining).unwrap();
    assert_ne!(
        movement.pose(initial),
        None,
        "movement.pose(initial) must not be None"
    );
    assert_eq!(
        movement.pose(selected),
        None,
        "movement.pose(selected) must be None"
    );
    let identity = Identity::new(&candidate, &rules).unwrap();
    production.context = Arc::new(Context {
        content: candidate,
        rules,
        identity,
    });

    let original = production.clone();
    let checkpoint = production.save().unwrap();
    assert_eq!(
        production.advance(input()),
        Err(ProductionFault::Unsupported(Unsupported::PoseContent(
            selected
        ))),
    );
    assert_eq!(production, original);
    assert_eq!(production.save().unwrap(), checkpoint);
}
