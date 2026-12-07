use super::super::{
    ProductionContent, ProductionFault, Unsupported,
    tests::{empty_world, movement, movement_frame, stimuli},
};
use std::sync::Arc;

#[test]
fn missing_selected_body_refuses_after_an_actual_pose_transition() {
    let (mut production, _, _) = movement();
    let mut control = production.clone();
    let world = empty_world();
    let world = world.whole();
    let input = || {
        movement_frame(
            super::super::MovementInputs {
                pad: types::button::UP,
                ..stimuli()
            },
            world,
        )
    };
    control.advance(input()).unwrap();
    let before = production.world().unwrap().movement.as_ref().unwrap();
    let after = control.world().unwrap().movement.as_ref().unwrap();
    let initial = before.pose;
    let selected = after.pose;
    assert_eq!(
        selected,
        player::pose::Pose {
            aim: player::pose::Aim::Up,
            ..initial
        }
    );

    let ProductionContent::Systems(content) = &mut Arc::make_mut(&mut production.context).content
    else {
        panic!("movement content");
    };
    let content = content.movement.as_mut().unwrap();
    content.poses.retain(|entry| entry.pose != selected);
    assert!(content.pose(initial).is_some());
    assert!(content.pose(selected).is_none());

    let before = production.clone();
    let checkpoint = production.save().unwrap();
    assert_eq!(
        production.advance(input()),
        Err(ProductionFault::Unsupported(Unsupported::PoseContent(
            selected
        ))),
    );
    assert_eq!(production, before);
    assert_eq!(production.save().unwrap(), checkpoint);
}
