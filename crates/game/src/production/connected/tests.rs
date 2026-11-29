use super::*;
#[test]
fn pins_keep_complete_inputs_and_playing_figure() {
    use canonical::model::{pin_holds, shape};
    assert_eq!(
        (
            shape::<inputs::Inputs>(),
            pin_holds::<PlayingPin>(),
            pin_holds::<AppearancePin>()
        ),
        (Ok(inputs::InputsPin::SHAPE), Ok(()), Ok(()))
    );
}

#[test]
fn a_refused_frame_is_outside_the_family_and_an_unknown_pose_is_the_movements() {
    let touch = types::Touch {
        cell: types::Cell { x: 1, y: 2 },
        way: types::Way::Look,
    };
    let refused = samus_movement::Unmoved::Refused(samus_movement::Refused {
        question: samus_movement::Question::Touch(touch),
        reason: world::Unqualified::Family,
    });
    assert_eq!(unmoved(&refused), Fault::Family);
    let room = samus_movement::Unmoved::Refused(samus_movement::Refused {
        question: samus_movement::Question::Touch(touch),
        reason: world::Unqualified::Room(crate::production::world::Refusal::PerTouch),
    });
    assert_eq!(unmoved(&room), Fault::Family);
    let pose = crate::production::tests::fixtures::samus().pose;
    let unknown: samus_movement::Unmoved<world::Unqualified> =
        samus_movement::Unmoved::UnknownPose(samus_movement::UnknownPose(pose));
    assert_eq!(unmoved(&unknown), Fault::Movement);
}
