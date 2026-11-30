#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MovedBy {
    Player,
    Demo,
    SomeoneElse,
    Elevator,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Facing {
    Away,
    Screen,
}

pub const fn she_can_switch(moved_by: MovedBy, facing: Facing) -> bool {
    match (moved_by, facing) {
        (MovedBy::Player | MovedBy::Demo, Facing::Away) => true,
        (MovedBy::SomeoneElse | MovedBy::Elevator, _) | (_, Facing::Screen) => false,
    }
}
