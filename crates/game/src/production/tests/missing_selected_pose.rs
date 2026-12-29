use super::super::{
    ProductionFault, Unsupported,
    tests::{empty_world, movement, movement_frame, stimuli},
};
use super::{Context, Identity};
use std::sync::Arc;

fn aiming_up(world: &crate::production::world::MovementWorld) -> super::super::AdvanceInput<'_> {
    movement_frame(
        super::super::MovementInputs {
            pad: types::button::UP,
            ..stimuli()
        },
        world,
    )
}

fn drop_selected_pose(
    content: super::super::ProductionContent,
    initial: player::pose::Pose,
    selected: player::pose::Pose,
) -> super::super::ProductionContent {
    let movement = content.movement.as_deref().unwrap();
    let remaining = data::assets::samus::map::MAP
        .iter()
        .filter(|entry| entry.key != selected)
        .map(|entry| movement.pose(entry.key).copied().unwrap())
        .collect();
    let trimmed = super::super::MovementContent {
        poses: super::MovementPoses::new(remaining).unwrap(),
    };
    assert_ne!(
        trimmed.pose(initial),
        None,
        "movement.pose(initial) must not be None"
    );
    assert_eq!(
        trimmed.pose(selected),
        None,
        "movement.pose(selected) must be None"
    );
    super::super::ProductionContent {
        movement: Some(Box::new(trimmed)),
        ..content
    }
}

#[test]
fn missing_selected_body_refuses_after_an_actual_pose_transition() {
    let super::super::tests::MovementFixture {
        production: admitted,
        content: complete,
        rules,
    } = movement();
    let mut control = admitted.clone();
    let world = empty_world();
    let input = || aiming_up(&world);
    let _ = control.advance(input()).unwrap();
    let initial = admitted.world().movement.as_ref().unwrap().pose;
    let selected = control.world().movement.as_ref().unwrap().pose;
    let aimed = player::pose::Pose {
        aim: player::pose::Aim::Up,
        ..initial
    };
    assert_eq!(selected, aimed);

    let candidate = drop_selected_pose(complete, initial, selected);
    let identity = Identity::new(&candidate, &rules).unwrap();
    let mut production = super::super::Production {
        context: Arc::new(Context {
            content: candidate,
            rules,
            identity,
        }),
        ..admitted
    };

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
