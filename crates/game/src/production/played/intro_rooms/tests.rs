#[test]
fn a_cell_outside_the_populated_rectangle_is_the_intros_refusal_and_a_touch_is_her_turns() {
    use tilemap::MotionRefusal;
    let refused = |reason| {
        super::super::Fault::Refused(player::movement::Refused {
            question: player::movement::Question::Touch(types::Touch {
                cell: types::Cell { x: 1, y: 2 },
                way: types::Way::Look,
            }),
            reason,
        })
    };
    assert_eq!(
        super::outside_room(refused(MotionRefusal::Outside)),
        super::Fault::OutsideRoom
    );
    assert_eq!(
        super::outside_room(refused(MotionRefusal::MissingTouchAnswer(types::Cell {
            x: 1,
            y: 2
        }))),
        super::Fault::Samus(refused(MotionRefusal::MissingTouchAnswer(types::Cell {
            x: 1,
            y: 2
        })))
    );
    assert_eq!(
        super::outside_room(super::super::Fault::Geometry),
        super::Fault::Samus(super::super::Fault::Geometry)
    );
}
