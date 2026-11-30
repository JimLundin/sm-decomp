use types::Pair;

use crate::scene::SpriteRef;

/// The room coordinates and camera scroll after Samus has taken her turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomView {
    pub centre: Pair<i32>,
    pub scroll: Pair<i32>,
}

/// A room-owned drawing with a whole-pixel room anchor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomFigure {
    pub sprite: SpriteRef,
    pub anchor: Pair<i32>,
}

/// The demo controls Samus and supplies the room's drawings in foreground order.
pub trait DiscoveryRoom {
    fn turn(&mut self) -> RoomView;
    fn figures(&mut self) -> Vec<RoomFigure>;
}
