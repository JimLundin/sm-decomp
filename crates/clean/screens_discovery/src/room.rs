use types::Pair;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomView {
    pub centre: Pair<i32>,
    pub scroll: Pair<i32>,
}

pub trait DiscoveryRoom {
    type Error;
    type Figures;

    fn turn(&mut self) -> Result<RoomView, Self::Error>;
    fn figures(&mut self) -> Self::Figures;
}
