use types::Facing;
use types::item_controls::ItemSwitchEligibility;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MovedBy {
    Player,
    Demo,
    SomeoneElse,
    Elevator,
}

pub(crate) const fn she_can_switch(moved_by: MovedBy, facing: Facing) -> ItemSwitchEligibility {
    match (moved_by, facing) {
        (MovedBy::Player | MovedBy::Demo, Facing::Left | Facing::Right) => {
            ItemSwitchEligibility::CanSwitch
        }
        (MovedBy::SomeoneElse | MovedBy::Elevator, _) | (_, Facing::Screen) => {
            ItemSwitchEligibility::CannotSwitch
        }
    }
}
