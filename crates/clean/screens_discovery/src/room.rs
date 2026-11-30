use types::Pair;

/// The room coordinates and camera scroll after Samus has taken her turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomView {
    pub centre: Pair<i32>,
    pub scroll: Pair<i32>,
}

/// The demo controls Samus and supplies its own room figures in foreground order.
pub trait DiscoveryRoom {
    type Error;
    type Figures;

    fn turn(&mut self) -> Result<RoomView, Self::Error>;
    fn figures(&mut self) -> Self::Figures;
}
