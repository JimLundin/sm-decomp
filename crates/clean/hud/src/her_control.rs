use types::Facing;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MovedBy {
    Player,
    Demo,
    SomeoneElse,
    Elevator,
}

pub const fn she_can_switch(moved_by: MovedBy, facing: Facing) -> bool {
    match (moved_by, facing) {
        (MovedBy::Player | MovedBy::Demo, Facing::Left | Facing::Right) => true,
        (MovedBy::SomeoneElse | MovedBy::Elevator, _) | (_, Facing::Screen) => false,
    }
}
