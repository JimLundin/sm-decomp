use types::Pair;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomView {
    pub centre: Pair<i32>,
    pub scroll: Pair<i32>,
}
