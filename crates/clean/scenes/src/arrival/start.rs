use enum_map::Enum;
use render::RowColours;
use serde::{Deserialize, Serialize};
use types::{Pair, Px, StationId};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Start {
    pub place: Pair<Px>,
    pub view: Pair<Px>,
    pub station: StationId,
    pub own: RowColours,
}

/// Her suit's sixteen colours as it stands, which the arrival shows in her block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArrivalSuitColours(pub RowColours);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum)]
pub enum LoadingNews {
    MusicPauseBegins,
    StartReady,
}
