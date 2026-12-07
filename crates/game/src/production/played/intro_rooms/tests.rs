#[test]
fn a_cell_outside_the_populated_rectangle_is_the_intros_refusal_and_a_touch_is_her_turns() {
    use crate::production::world::Refusal;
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
