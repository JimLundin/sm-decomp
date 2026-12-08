use super::*;

#[test]
fn a_refused_frame_is_outside_the_family_and_an_unknown_pose_is_the_movements() {
    let touch = types::Touch {
        cell: types::Cell { x: 1, y: 2 },
        way: types::Way::Look,
    };
    let refused = player::movement::Unmoved::Refused(player::movement::Refused {
        question: player::movement::Question::Touch(touch),
        reason: world::Unqualified::Family,
    });
    assert_eq!(unmoved(&refused), Fault::Family);
    let room = player::movement::Unmoved::Refused(player::movement::Refused {
        question: player::movement::Question::Touch(touch),
        reason: world::Unqualified::Room(tilemap::MotionRefusal::MissingTouchAnswer(touch.cell)),
    });
    assert_eq!(unmoved(&room), Fault::Family);
    let pose = crate::production::tests::fixtures::samus().pose;
    let unknown: player::movement::Unmoved<world::Unqualified> =
        player::movement::Unmoved::UnknownPose(player::movement::UnknownPose(pose));
    assert_eq!(unmoved(&unknown), Fault::Movement);
}
