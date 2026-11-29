#[test]
fn intro_room_state_pins_hold() {
    assert_eq!(super::validate_pins(), Ok(()));
}

#[test]
fn a_cell_outside_the_populated_rectangle_is_the_intros_refusal_and_a_touch_is_her_turns() {
    use crate::production::world::Refusal;
    let refused = |reason| {
        super::super::Fault::Refused(samus_movement::Refused {
            question: samus_movement::Question::Touch(types::Touch {
                cell: types::Cell { x: 1, y: 2 },
                way: types::Way::Look,
            }),
            reason,
        })
    };
    assert_eq!(
        super::outside_room(refused(Refusal::PastTheCells)),
        super::Fault::OutsideRoom
    );
    assert_eq!(
        super::outside_room(refused(Refusal::PastTheRow)),
        super::Fault::OutsideRoom
    );
    assert_eq!(
        super::outside_room(refused(Refusal::PerTouch)),
        super::Fault::Samus(refused(Refusal::PerTouch))
    );
    assert_eq!(
        super::outside_room(super::super::Fault::Geometry),
        super::Fault::Samus(super::super::Fault::Geometry)
    );
}
